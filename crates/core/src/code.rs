//! Recognises instructions that read a field of a structure, to find the code that uses it.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Width {
    Byte,
    Word,
    Double,
}

/// A read at an offset from some register.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Read {
    pub width: Width,
    pub offset: u32,
}

/// The instruction at the start of `code`, if it is a `movzx` from memory or a plain `mov` to a register of 32 bits.
fn read(code: &[u8]) -> Option<Read> {
    let (width, operand) = match *code {
        [0x0F, 0xB6, ref rest @ ..] => (Width::Byte, rest),
        [0x0F, 0xB7, ref rest @ ..] => (Width::Word, rest),
        [0x8B, ref rest @ ..] => (Width::Double, rest),
        _ => return None,
    };
    let (&form, mut rest) = operand.split_first()?;
    const INDEXED: u8 = 4;
    if form & 7 == INDEXED {
        rest = rest.get(1..)?;
    }
    let offset = match form >> 6 {
        1 => u32::from(*rest.first().filter(|o| **o < 0x80)?),
        2 => u32::from_le_bytes(*rest.first_chunk()?),
        _ => return None,
    };
    Some(Read { width, offset })
}

/// Where `code` reads one of the `wanted` fields. Bytes inside other instructions can look like this too.
pub fn reads(code: &[u8], wanted: &[Read]) -> Vec<(usize, Read)> {
    let all = (0..code.len()).filter_map(|at| Some((at, read(&code[at..])?)));
    all.filter(|(_, r)| wanted.contains(r)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_reads_of_fields() {
        let code = [
            0x0F, 0xB6, 0x40, 0x21, // movzx eax, byte ptr [rax+0x21]
            0x0F, 0xB7, 0x4B, 0x22, // movzx ecx, word ptr [rbx+0x22]
            0x8B, 0x84, 0xC1, 0x24, 0x01, 0, 0, // mov eax, [rcx+rax*8+0x124]
            0x8B, 0x91, 0x2C, 0x01, 0, 0, // mov edx, [rcx+0x12c]
            0x0F, 0xB6, 0xC1, // movzx eax, cl
            0x8B,
        ];
        let field = |width, offset| Read { width, offset };
        let wanted = [
            field(Width::Byte, 0x21),
            field(Width::Word, 0x22),
            field(Width::Double, 0x124),
            field(Width::Double, 0x12C),
        ];
        let found = reads(&code, &wanted);
        assert_eq!(found.iter().map(|f| f.0).collect::<Vec<_>>(), [0, 4, 8, 15]);
        assert_eq!(found.iter().map(|f| f.1).collect::<Vec<_>>(), wanted);
        assert!(reads(&code, &[field(Width::Word, 0x21)]).is_empty());
    }
}
