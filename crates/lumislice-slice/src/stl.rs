use crate::{Mesh, Tri};
use std::fs;
use std::path::Path;

#[derive(thiserror::Error, Debug)]
pub enum StlError {
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid STL: {0}")]
    Invalid(String),
}

pub fn load_stl(path: impl AsRef<Path>) -> Result<Mesh, StlError> {
    let bytes = fs::read(path)?;
    from_bytes(&bytes)
}

pub fn from_bytes(bytes: &[u8]) -> Result<Mesh, StlError> {
    if looks_like_ascii(bytes) {
        match std::str::from_utf8(bytes) {
            Ok(text) => match parse_ascii(text) {
                Ok(mesh) => return Ok(mesh),
                Err(ascii_error) => {
                    if !has_exact_binary_length(bytes) {
                        return Err(ascii_error);
                    }
                }
            },
            Err(_) if !has_exact_binary_length(bytes) => {
                return Err(StlError::Invalid(
                    "ASCII STL is not valid UTF-8 and binary length does not match".into(),
                ));
            }
            Err(_) => {}
        }
    }

    if bytes.len() >= 84 {
        parse_binary(bytes)
    } else {
        Err(StlError::Invalid(
            "file is neither an ASCII solid nor a complete binary STL".into(),
        ))
    }
}

fn looks_like_ascii(bytes: &[u8]) -> bool {
    let text = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .map_or(&[][..], |start| &bytes[start..]);
    text.starts_with(b"solid") && text.get(5).is_some_and(|b| b.is_ascii_whitespace())
}

fn has_exact_binary_length(bytes: &[u8]) -> bool {
    bytes.len() >= 84
        && u32::from_le_bytes(bytes[80..84].try_into().unwrap())
            .try_into()
            .ok()
            .and_then(|count: usize| count.checked_mul(50))
            .and_then(|size| size.checked_add(84))
            == Some(bytes.len())
}

fn parse_binary(bytes: &[u8]) -> Result<Mesh, StlError> {
    if !has_exact_binary_length(bytes) {
        return Err(StlError::Invalid(
            "binary triangle count does not match file length".into(),
        ));
    }

    let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    let mut tris = Vec::with_capacity(count);
    for (index, record) in bytes[84..].chunks_exact(50).enumerate() {
        let mut tri: Tri = [[0.0; 3]; 3];
        for (vertex_index, vertex) in tri.iter_mut().enumerate() {
            let start = 12 + vertex_index * 12;
            for axis in 0..3 {
                let offset = start + axis * 4;
                vertex[axis] = f32::from_le_bytes(record[offset..offset + 4].try_into().unwrap());
            }
            if !vertex.iter().all(|coordinate| coordinate.is_finite()) {
                return Err(StlError::Invalid(format!(
                    "triangle {index} has a non-finite vertex"
                )));
            }
        }
        tris.push(tri);
    }
    Ok(Mesh { tris })
}

fn parse_ascii(text: &str) -> Result<Mesh, StlError> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let first = lines
        .next()
        .ok_or_else(|| StlError::Invalid("empty ASCII STL".into()))?;
    if first.split_whitespace().next() != Some("solid") {
        return Err(StlError::Invalid("ASCII STL must start with solid".into()));
    }

    let mut tris = Vec::new();
    let mut ended = false;
    while let Some(line) = lines.next() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("facet") => {
                if words.next() != Some("normal") || parse_coordinates(words).is_none() {
                    return Err(StlError::Invalid("malformed facet normal".into()));
                }
                expect_line(&mut lines, "outer loop")?;
                let mut tri: Tri = [[0.0; 3]; 3];
                for vertex in &mut tri {
                    let vertex_line = lines.next().ok_or_else(|| {
                        StlError::Invalid("facet ended before three vertices".into())
                    })?;
                    let mut words = vertex_line.split_whitespace();
                    if words.next() != Some("vertex") {
                        return Err(StlError::Invalid("expected vertex".into()));
                    }
                    *vertex = parse_coordinates(words).ok_or_else(|| {
                        StlError::Invalid("malformed or non-finite vertex".into())
                    })?;
                }
                expect_line(&mut lines, "endloop")?;
                expect_line(&mut lines, "endfacet")?;
                tris.push(tri);
            }
            Some("endsolid") => {
                ended = true;
                if lines.next().is_some() {
                    return Err(StlError::Invalid("content after endsolid".into()));
                }
                break;
            }
            _ => return Err(StlError::Invalid(format!("unexpected line: {line}"))),
        }
    }

    if ended {
        Ok(Mesh { tris })
    } else {
        Err(StlError::Invalid("missing endsolid".into()))
    }
}

fn expect_line<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
    expected: &str,
) -> Result<(), StlError> {
    match lines.next() {
        Some(line) if line == expected => Ok(()),
        _ => Err(StlError::Invalid(format!("expected {expected}"))),
    }
}

fn parse_coordinates<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<[f32; 3]> {
    let mut coordinates = [0.0; 3];
    for coordinate in &mut coordinates {
        let value = words.next()?.parse::<f32>().ok()?;
        if !value.is_finite() {
            return None;
        }
        *coordinate = value;
    }
    if words.next().is_some() {
        return None;
    }
    Some(coordinates)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASCII_CUBE: &str = r#"solid cube
facet normal 0 0 -1
outer loop
vertex 0 0 0
vertex 0 10 0
vertex 10 10 0
endloop
endfacet
facet normal 0 0 -1
outer loop
vertex 0 0 0
vertex 10 10 0
vertex 10 0 0
endloop
endfacet
facet normal 0 0 1
outer loop
vertex 0 0 10
vertex 10 0 10
vertex 10 10 10
endloop
endfacet
facet normal 0 0 1
outer loop
vertex 0 0 10
vertex 10 10 10
vertex 0 10 10
endloop
endfacet
facet normal 0 -1 0
outer loop
vertex 0 0 0
vertex 10 0 0
vertex 10 0 10
endloop
endfacet
facet normal 0 -1 0
outer loop
vertex 0 0 0
vertex 10 0 10
vertex 0 0 10
endloop
endfacet
facet normal 1 0 0
outer loop
vertex 10 0 0
vertex 10 10 0
vertex 10 10 10
endloop
endfacet
facet normal 1 0 0
outer loop
vertex 10 0 0
vertex 10 10 10
vertex 10 0 10
endloop
endfacet
facet normal 0 1 0
outer loop
vertex 10 10 0
vertex 0 10 0
vertex 0 10 10
endloop
endfacet
facet normal 0 1 0
outer loop
vertex 10 10 0
vertex 0 10 10
vertex 10 10 10
endloop
endfacet
facet normal -1 0 0
outer loop
vertex 0 10 0
vertex 0 0 0
vertex 0 0 10
endloop
endfacet
facet normal -1 0 0
outer loop
vertex 0 10 0
vertex 0 0 10
vertex 0 10 10
endloop
endfacet
endsolid cube
"#;

    fn assert_cube(mesh: &Mesh) {
        assert_eq!(mesh.tris.len(), 12);
        let (lo, hi) = mesh.bounds();
        assert_eq!(lo, [0.0; 3]);
        assert_eq!(hi, [10.0; 3]);
        assert_eq!(crate::slice_at_z(mesh, 5.0).len(), 8);
    }

    #[test]
    fn loads_ascii_cube() {
        assert_cube(&from_bytes(ASCII_CUBE.as_bytes()).unwrap());
    }

    #[test]
    fn loads_binary_cube() {
        let ascii = from_bytes(ASCII_CUBE.as_bytes()).unwrap();
        let mut bytes = vec![0u8; 80];
        bytes.extend_from_slice(&(ascii.tris.len() as u32).to_le_bytes());
        for tri in ascii.tris {
            bytes.extend_from_slice(&[0u8; 12]);
            for vertex in tri {
                for coordinate in vertex {
                    bytes.extend_from_slice(&coordinate.to_le_bytes());
                }
            }
            bytes.extend_from_slice(&0u16.to_le_bytes());
        }

        assert_cube(&from_bytes(&bytes).unwrap());
    }

    #[test]
    fn rejects_truncated_binary_cube() {
        let mut bytes = vec![0u8; 80];
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 49]);
        assert!(from_bytes(&bytes).is_err());
    }

    #[test]
    fn rejects_non_finite_ascii_vertex() {
        let text = ASCII_CUBE.replacen("vertex 10 10 0", "vertex NaN 10 0", 1);
        assert!(from_bytes(text.as_bytes()).is_err());
    }
}
