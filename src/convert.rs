// Turns an RVC .pth checkpoint (or a .zip holding one) into an .onnx voice model the app can run.
// The network layout comes from small built-in templates (assets/rvc/*.onnx.z, zlib: RVC 2.2's own model code
// exported by assets/rvc/make_templates.py with the weights left out); the weights come from the .pth.
// The .pth pickle is only read as data, never executed. Skipped: models without pitch (nof0), .index files.
use std::collections::HashMap;
use std::error::Error;

pub const TEMPLATES: [(&str, &[u8]); 6] = [
    ("v2 40k", include_bytes!("../assets/rvc/rvc-v2-40k.onnx.z")),
    ("v2 48k", include_bytes!("../assets/rvc/rvc-v2-48k.onnx.z")),
    ("v2 32k", include_bytes!("../assets/rvc/rvc-v2-32k.onnx.z")),
    ("v1 40k", include_bytes!("../assets/rvc/rvc-v1-40k.onnx.z")),
    ("v1 48k", include_bytes!("../assets/rvc/rvc-v1-48k.onnx.z")),
    ("v1 32k", include_bytes!("../assets/rvc/rvc-v1-32k.onnx.z")),
];

type Res<T> = Result<T, Box<dyn Error>>;

/// Converts .pth or .zip bytes into .onnx bytes, using the first template every weight fits; also returns its name ("v2 40k").
pub fn convert<'a>(file: &[u8], templates: &[(&'a str, &[u8])]) -> Res<(&'a str, Vec<u8>)> {
    let pth = if zip_entries(file)?.iter().any(|e| e.name.ends_with("data.pkl")) { file.to_vec() } else { pth_in_zip(file)? };
    let weights = read_pth(&pth)?;
    for (name, t) in templates {
        let t = miniz_oxide::inflate::decompress_to_vec_zlib(t).map_err(|_| "broken built-in template")?;
        if let Some(out) = fill(&t, &weights)? {
            return Ok((name, out));
        }
    }
    Err("not a supported RVC model (v1 or v2, with pitch)".into())
}

// ---- zip (just enough for PyTorch checkpoints and zips holding them) ----

struct Entry {
    name: String,
    method: u16,
    size: usize,
    data: usize, // offset of the stored bytes
}

fn u16_at(b: &[u8], i: usize) -> Res<u16> {
    Ok(u16::from_le_bytes(b.get(i..i + 2).ok_or("file is cut short")?.try_into()?))
}
fn u32_at(b: &[u8], i: usize) -> Res<u32> {
    Ok(u32::from_le_bytes(b.get(i..i + 4).ok_or("file is cut short")?.try_into()?))
}

fn zip_entries(b: &[u8]) -> Res<Vec<Entry>> {
    let eocd = (0..b.len().saturating_sub(21)).rev().take(65_557).find(|&i| b[i..].starts_with(b"PK\x05\x06")).ok_or("not a zip file")?;
    let (count, mut p) = (u16_at(b, eocd + 10)? as usize, u32_at(b, eocd + 16)? as usize);
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if u32_at(b, p)? != 0x0201_4b50 {
            return Err("broken zip directory".into());
        }
        let (method, size) = (u16_at(b, p + 10)?, u32_at(b, p + 20)? as usize);
        let (nlen, xlen, clen) = (u16_at(b, p + 28)? as usize, u16_at(b, p + 30)? as usize, u16_at(b, p + 32)? as usize);
        let local = u32_at(b, p + 42)? as usize;
        let name = String::from_utf8_lossy(b.get(p + 46..p + 46 + nlen).ok_or("broken zip")?).into_owned();
        let data = local + 30 + u16_at(b, local + 26)? as usize + u16_at(b, local + 28)? as usize;
        out.push(Entry { name, method, size, data });
        p += 46 + nlen + xlen + clen;
    }
    Ok(out)
}

fn read_entry(b: &[u8], e: &Entry, unpacked: usize) -> Res<Vec<u8>> {
    let raw = b.get(e.data..e.data + e.size).ok_or("broken zip entry")?;
    match e.method {
        0 => Ok(raw.to_vec()),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, unpacked).map_err(|_| "couldn't unpack the zip".into()),
        _ => Err("unsupported zip compression".into()),
    }
}

fn pth_in_zip(b: &[u8]) -> Res<Vec<u8>> {
    let es = zip_entries(b)?;
    // the voice, not training checkpoints (G_/D_) that some zips also carry
    let pths: Vec<&Entry> = es.iter().filter(|e| e.name.to_lowercase().ends_with(".pth")).collect();
    let base = |e: &&Entry| e.name.rsplit('/').next().unwrap_or(&e.name).to_lowercase();
    let e = pths.iter().find(|e| !base(e).starts_with("g_") && !base(e).starts_with("d_")).or(pths.first()).ok_or("no .pth file in the zip")?;
    read_entry(b, e, 2 << 30)
}

// ---- pickle: a data-only reader for torch.save() files ----

#[derive(Clone, Debug)]
enum V {
    None,
    Int(i64),
    Str(String),
    List(Vec<V>),
    Dict(Vec<(V, V)>),
    Global(String),
    Storage(String, String), // storage key, storage type
    Tensor { key: String, dtype: String, offset: usize, shape: Vec<usize>, stride: Vec<usize> },
    Other,
}

fn ints(v: &V) -> Res<Vec<usize>> {
    match v {
        V::List(xs) => xs.iter().map(|x| if let V::Int(i) = x { Ok(*i as usize) } else { Err("bad tensor shape".into()) }).collect(),
        _ => Err("bad tensor shape".into()),
    }
}

fn pickle(p: &[u8]) -> Res<V> {
    let (mut st, mut marks, mut memo): (Vec<V>, Vec<usize>, HashMap<u32, V>) = (vec![], vec![], HashMap::new());
    let mut i = 0;
    let take = |i: &mut usize, n: usize| -> Res<&[u8]> {
        let s = p.get(*i..*i + n).ok_or("checkpoint is cut short")?;
        *i += n;
        Ok(s)
    };
    let pop = |st: &mut Vec<V>| st.pop().ok_or("broken checkpoint");
    loop {
        let op = take(&mut i, 1)?[0];
        match op {
            0x80 => i += 1,                                    // PROTO
            0x95 => i += 8,                                    // FRAME
            b'.' => return pop(&mut st).map_err(Into::into),   // STOP
            b'}' => st.push(V::Dict(vec![])),
            b']' | b')' => st.push(V::List(vec![])),
            b'N' => st.push(V::None),
            0x88 | 0x89 => st.push(V::Int((op == 0x88) as i64)),
            b'(' => marks.push(st.len()),
            b'J' => st.push(V::Int(i32::from_le_bytes(take(&mut i, 4)?.try_into()?) as i64)),
            b'K' => st.push(V::Int(take(&mut i, 1)?[0] as i64)),
            b'M' => st.push(V::Int(u16::from_le_bytes(take(&mut i, 2)?.try_into()?) as i64)),
            0x8a => {
                let n = take(&mut i, 1)?[0] as usize;
                let b = take(&mut i, n)?;
                let mut v = [if b.last().is_some_and(|x| x & 0x80 != 0) { 0xff } else { 0 }; 8];
                v[..n.min(8)].copy_from_slice(&b[..n.min(8)]);
                st.push(V::Int(i64::from_le_bytes(v)));
            }
            b'G' => {
                take(&mut i, 8)?;
                st.push(V::Other);
            }
            b'X' | 0x8c | b'T' | b'U' | b'B' | b'C' => {
                let n = match op {
                    b'X' | b'T' | b'B' => u32::from_le_bytes(take(&mut i, 4)?.try_into()?) as usize,
                    _ => take(&mut i, 1)?[0] as usize,
                };
                st.push(V::Str(String::from_utf8_lossy(take(&mut i, n)?).into_owned()));
            }
            b'c' => {
                let line = |i: &mut usize| -> Res<String> {
                    let end = p[*i..].iter().position(|&c| c == b'\n').ok_or("broken checkpoint")?;
                    let s = String::from_utf8_lossy(&p[*i..*i + end]).into_owned();
                    *i += end + 1;
                    Ok(s)
                };
                let (m, n) = (line(&mut i)?, line(&mut i)?);
                st.push(V::Global(format!("{m}.{n}")));
            }
            0x93 => {
                let (n, m) = (pop(&mut st)?, pop(&mut st)?);
                let s = |v: V| if let V::Str(s) = v { s } else { String::new() };
                st.push(V::Global(format!("{}.{}", s(m), s(n))));
            }
            b'q' => {
                let k = take(&mut i, 1)?[0] as u32;
                memo.insert(k, st.last().ok_or("broken checkpoint")?.clone());
            }
            b'r' => {
                let k = u32::from_le_bytes(take(&mut i, 4)?.try_into()?);
                memo.insert(k, st.last().ok_or("broken checkpoint")?.clone());
            }
            0x94 => {
                memo.insert(memo.len() as u32, st.last().ok_or("broken checkpoint")?.clone());
            }
            b'h' => st.push(memo.get(&(take(&mut i, 1)?[0] as u32)).ok_or("broken checkpoint")?.clone()),
            b'j' => st.push(memo.get(&u32::from_le_bytes(take(&mut i, 4)?.try_into()?)).ok_or("broken checkpoint")?.clone()),
            b't' => {
                let m = marks.pop().ok_or("broken checkpoint")?;
                let items = st.split_off(m);
                st.push(V::List(items));
            }
            0x85..=0x87 => {
                let items = st.split_off(st.len().checked_sub((op - 0x84) as usize).ok_or("broken checkpoint")?);
                st.push(V::List(items));
            }
            b'a' => {
                let x = pop(&mut st)?;
                if let Some(V::List(l)) = st.last_mut() {
                    l.push(x);
                }
            }
            b'e' => {
                let m = marks.pop().ok_or("broken checkpoint")?;
                let items = st.split_off(m);
                if let Some(V::List(l)) = st.last_mut() {
                    l.extend(items);
                }
            }
            b's' => {
                let (v, k) = (pop(&mut st)?, pop(&mut st)?);
                if let Some(V::Dict(d)) = st.last_mut() {
                    d.push((k, v));
                }
            }
            b'u' => {
                let m = marks.pop().ok_or("broken checkpoint")?;
                let items = st.split_off(m);
                if let Some(V::Dict(d)) = st.last_mut() {
                    d.extend(items.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0].clone(), c[1].clone())));
                }
            }
            b'Q' => {
                // persistent id ('storage', torch.HalfStorage, key, location, numel)
                let pid = pop(&mut st)?;
                let V::List(f) = pid else { return Err("broken checkpoint".into()) };
                match (f.get(1), f.get(2)) {
                    (Some(V::Global(t)), Some(V::Str(k))) => st.push(V::Storage(k.clone(), t.clone())),
                    _ => return Err("unsupported checkpoint storage".into()),
                }
            }
            b'R' | 0x81 => {
                let (args, f) = (pop(&mut st)?, pop(&mut st)?);
                st.push(match (f, args) {
                    (V::Global(g), V::List(a)) if g.ends_with("_rebuild_tensor_v2") => match (a.first(), a.get(1)) {
                        (Some(V::Storage(key, dtype)), Some(V::Int(off))) => {
                            V::Tensor { key: key.clone(), dtype: dtype.clone(), offset: *off as usize, shape: ints(&a[2])?, stride: ints(&a[3])? }
                        }
                        _ => return Err("broken tensor in checkpoint".into()),
                    },
                    (V::Global(g), _) if g.ends_with("OrderedDict") => V::Dict(vec![]),
                    _ => V::Other,
                });
            }
            b'b' => {
                pop(&mut st)?; // BUILD state: ignored (only OrderedDict metadata here)
            }
            _ => return Err(format!("unsupported checkpoint content (pickle op 0x{op:02x})").into()),
        }
    }
}

/// name -> (shape, f32 values) for every tensor in the checkpoint's "weight" dict.
fn read_pth(pth: &[u8]) -> Res<HashMap<String, (Vec<usize>, Vec<f32>)>> {
    let es = zip_entries(pth)?;
    let pkl = es.iter().find(|e| e.name.ends_with("data.pkl")).ok_or("not a PyTorch checkpoint")?;
    let prefix = &pkl.name[..pkl.name.len() - "data.pkl".len()];
    let V::Dict(top) = pickle(&read_entry(pth, pkl, pkl.size)?)? else { return Err("not an RVC checkpoint".into()) };
    let weights = top.iter().find(|(k, _)| matches!(k, V::Str(s) if s == "weight")).map(|(_, v)| v).ok_or("no weights in checkpoint (not RVC?)")?;
    let V::Dict(weights) = weights else { return Err("not an RVC checkpoint".into()) };
    let mut out = HashMap::new();
    for (k, v) in weights {
        let (V::Str(name), V::Tensor { key, dtype, offset, shape, stride }) = (k, v) else { continue };
        let n: usize = shape.iter().product();
        let contiguous: Vec<usize> = (0..shape.len()).map(|d| shape[d + 1..].iter().product()).collect();
        if n > 1 && *stride != contiguous {
            return Err(format!("{name}: unsupported tensor layout").into());
        }
        let e = es.iter().find(|e| e.name == format!("{prefix}data/{key}")).ok_or("checkpoint is missing data")?;
        let raw = read_entry(pth, e, e.size)?;
        let vals: Vec<f32> = match dtype.rsplit('.').next() {
            Some("HalfStorage") => raw.get(offset * 2..(offset + n) * 2).ok_or("bad tensor size")?.chunks(2).map(|c| half::f16::from_le_bytes([c[0], c[1]]).to_f32()).collect(),
            Some("FloatStorage") => raw.get(offset * 4..(offset + n) * 4).ok_or("bad tensor size")?.chunks(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect(),
            Some("BFloat16Storage") => raw.get(offset * 2..(offset + n) * 2).ok_or("bad tensor size")?.chunks(2).map(|c| half::bf16::from_le_bytes([c[0], c[1]]).to_f32()).collect(),
            _ => return Err(format!("{name}: unsupported number type {dtype}").into()),
        };
        out.insert(name.clone(), (shape.clone(), vals));
    }
    Ok(out)
}

// ---- protobuf: put weights into the template's initializers ----

fn varint(b: &[u8], i: &mut usize) -> Res<u64> {
    let mut v = 0u64;
    for s in (0..64).step_by(7) {
        let c = *b.get(*i).ok_or("broken template")?;
        *i += 1;
        v |= ((c & 0x7f) as u64) << s;
        if c & 0x80 == 0 {
            return Ok(v);
        }
    }
    Err("broken template".into())
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// Splits a protobuf message into (field number, wire type, whole field bytes, payload range).
fn fields(b: &[u8]) -> Res<Vec<(u64, u64, std::ops::Range<usize>, std::ops::Range<usize>)>> {
    let (mut i, mut out) = (0, vec![]);
    while i < b.len() {
        let start = i;
        let tag = varint(b, &mut i)?;
        let body = match tag & 7 {
            0 => {
                let s = i;
                varint(b, &mut i)?;
                s..i
            }
            1 => (i..i + 8, i += 8).0,
            2 => {
                let n = varint(b, &mut i)? as usize;
                (i..i + n, i += n).0
            }
            5 => (i..i + 4, i += 4).0,
            _ => return Err("broken template".into()),
        };
        if i > b.len() {
            return Err("broken template".into());
        }
        out.push((tag >> 3, tag & 7, start..i, body));
    }
    Ok(out)
}

fn put_bytes(out: &mut Vec<u8>, field: u64, data: &[u8]) {
    put_varint(out, field << 3 | 2);
    put_varint(out, data.len() as u64);
    out.extend_from_slice(data);
}

/// The template with weights filled in, or None when the checkpoint doesn't fit this template.
fn fill(template: &[u8], w: &HashMap<String, (Vec<usize>, Vec<f32>)>) -> Res<Option<Vec<u8>>> {
    let mut model = Vec::with_capacity(w.values().map(|t| t.1.len() * 4).sum::<usize>() + template.len());
    for (f, _, whole, body) in fields(template)? {
        if f != 7 {
            model.extend_from_slice(&template[whole]);
            continue;
        }
        let g = &template[body];
        let mut graph = Vec::with_capacity(model.capacity());
        for (gf, _, gwhole, gbody) in fields(g)? {
            if gf != 5 {
                graph.extend_from_slice(&g[gwhole]);
                continue;
            }
            let t = &g[gbody];
            let (mut dims, mut name) = (vec![], String::new());
            for (tf, wt, _, tbody) in fields(t)? {
                match (tf, wt) {
                    (1, 0) => dims.push(varint(t, &mut tbody.start.clone())? as usize),
                    (1, 2) => {
                        let mut j = tbody.start;
                        while j < tbody.end {
                            dims.push(varint(t, &mut j)? as usize);
                        }
                    }
                    (8, 2) => name = String::from_utf8_lossy(&t[tbody]).into_owned(),
                    _ => {}
                }
            }
            let Some((shape, vals)) = w.get(&name) else { return Ok(None) };
            let n: usize = dims.iter().product();
            // Speaker table: the template holds one speaker, the app always uses speaker 0.
            let fits = shape == &dims || (name == "emb_g.weight" && shape.len() == 2 && shape[1..] == dims[1..] && vals.len() >= n);
            if !fits {
                return Ok(None);
            }
            let raw: Vec<u8> = vals[..n].iter().flat_map(|v| v.to_le_bytes()).collect();
            let mut tensor = t.to_vec();
            put_bytes(&mut tensor, 9, &raw);
            put_bytes(&mut graph, 5, &tensor);
        }
        put_bytes(&mut model, 7, &graph);
    }
    Ok(Some(model))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// tests/fixtures/make_pth.py: y = x * w + b + sum(emb_g row 0), half-precision weights in a torch.save() file.
    #[test]
    fn converts_checkpoint_and_zip() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let template = std::fs::read(dir.join("tiny-template.onnx.z")).unwrap();
        for file in ["tiny.pth", "tiny.zip"] {
            let (_, onnx) = convert(&std::fs::read(dir.join(file)).unwrap(), &[("tiny", &template)]).unwrap();
            let env = crate::ai::ENV.as_ref().unwrap();
            let mut s = ort::session::Session::builder(env).unwrap().commit_from_memory(&onnx).unwrap();
            let out = s.run(ort::inputs!["x" => ort::value::Tensor::from_array(([3usize], vec![1.0f32, 2.0, 3.0])).unwrap()]).unwrap();
            let y = out[0].try_extract_tensor::<f32>().unwrap().1.to_vec();
            // w = [1, 2, 3], b = 0.5, emb_g row 0 = [1, 2]
            assert_eq!(y, [1.0 + 0.5 + 3.0, 4.0 + 0.5 + 3.0, 9.0 + 0.5 + 3.0], "{file}");
        }
        assert!(convert(b"not a zip", &[]).is_err());
    }

    /// AI_PTH=<file.pth or .zip> cargo test --release -- --ignored real_pth: writes <file>.onnx next to it.
    #[test]
    #[ignore]
    fn real_pth() {
        let Some(p) = std::env::var_os("AI_PTH") else { return };
        let (_, onnx) = convert(&std::fs::read(&p).unwrap(), &TEMPLATES).unwrap();
        std::fs::write(std::path::Path::new(&p).with_extension("onnx"), onnx).unwrap();
    }
}
