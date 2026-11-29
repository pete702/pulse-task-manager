//! Logical-processor topology parsing for hybrid CPU detection (Windows only).
#[cfg(target_os = "windows")]
use super::hybrid_cores::compute_hybrid_masks;

#[cfg(target_os = "windows")]
pub(crate) const REL: u32 = 0;

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
extern "system" {
    fn GetLogicalProcessorInformationEx(
        relationship: u32,
        buffer: *mut u8,
        length: *mut u32,
    ) -> i32;
}

#[cfg(target_os = "windows")]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct GroupAffinity {
    pub(crate) mask: usize,
    pub(crate) group: u16,
    pub(crate) reserved: [u16; 3],
}

#[cfg(target_os = "windows")]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct ProcessorRelationship {
    pub(crate) flags: u8,
    pub(crate) efficiency_class: u8,
    pub(crate) reserved: [u8; 20],
    pub(crate) group_count: u16,
    pub(crate) group_mask: [GroupAffinity; 1],
}

#[cfg(target_os = "windows")]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct LogicalProcessorInfoEx {
    pub(crate) relationship: u32,
    pub(crate) size: u32,
    pub(crate) processor: ProcessorRelationship,
}

/// Reads one record from an 8-byte aligned `Vec<u64>` at any byte offset.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub(crate) fn read_record(words: &[u64], offset: usize) -> LogicalProcessorInfoEx {
    let ptr = unsafe { (words.as_ptr() as *const u8).add(offset) } as *const LogicalProcessorInfoEx;
    unsafe { std::ptr::read_unaligned(ptr) }
}
/// Strict bounded parse of `GetLogicalProcessorInformationEx` bytes.
#[cfg(target_os = "windows")]
pub(crate) fn parse_core_records(words: &[u64], used: usize) -> (Vec<(u8, usize)>, bool) {
    let need = std::mem::size_of::<LogicalProcessorInfoEx>();
    let len = used.min(words.len() * 8);
    let mut cores = Vec::new();
    let (mut offset, mut bad) = (0usize, false);
    while offset + need <= len {
        let record = read_record(words, offset);
        let size = record.size as usize;
        if size < need || offset + size > len {
            bad = true;
            break;
        }
        if record.relationship == REL && record.processor.group_count == 1 {
            cores.push((record.processor.efficiency_class, record.processor.group_mask[0].mask));
        }
        offset += size;
    }
    if offset < len {
        bad = true; // non-empty trailing bytes are a truncated record
    }
    (cores, bad)
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub(crate) fn windows_detect() -> Option<(usize, usize)> {
    let mut length = 0u32;
    unsafe { GetLogicalProcessorInformationEx(REL, std::ptr::null_mut(), &mut length) };
    if length == 0 {
        return None;
    }
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    let ptr = buffer.as_mut_ptr() as *mut u8;
    if unsafe { GetLogicalProcessorInformationEx(REL, ptr, &mut length) } == 0 {
        return None;
    }
    let (cores, bad) = parse_core_records(&buffer, length as usize);
    if bad {
        return None; // fail closed: never build affinity masks from partial records
    }
    let total: usize = cores.iter().map(|(_, mask)| mask.count_ones() as usize).sum();
    compute_hybrid_masks(&cores, total)
}
