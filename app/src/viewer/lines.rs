#[cfg(test)]
pub(super) fn line_starts(content: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (index, byte) in content.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(index + 1);
        }
    }
    starts
}

pub(super) fn line_of_byte(starts: &[usize], byte: usize) -> usize {
    match starts.binary_search(&byte) {
        Ok(index) => index,
        Err(index) => index.saturating_sub(1),
    }
}

/// Línea y columna **en bytes** (lo que espera `iter_at_line_index`).
pub(super) fn line_byte_col(starts: &[usize], byte: usize) -> (usize, usize) {
    let line = line_of_byte(starts, byte);
    (line, byte.saturating_sub(starts[line]))
}
