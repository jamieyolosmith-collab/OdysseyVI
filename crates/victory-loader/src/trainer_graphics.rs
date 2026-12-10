//! Session-local World menu settings for the 1.0.2.1 renderer.
//! Reference: larpcity/larp, crates/larp-game/src/hooks.rs (stream_band and render_phases).
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};

static DETAIL: AtomicU8 = AtomicU8::new(0);
static FOLIAGE: AtomicU8 = AtomicU8::new(0);
static HAS_DETAIL: AtomicBool = AtomicBool::new(false);
static HAS_FOLIAGE: AtomicBool = AtomicBool::new(false);

pub(super) fn texture_label() -> &'static str {
    if !HAS_DETAIL.load(Relaxed) {
        return "Unavailable on this build";
    }
    ["Full", "1 level down", "2 levels down"][DETAIL.load(Relaxed) as usize]
}
pub(super) fn foliage_label() -> &'static str {
    if !HAS_FOLIAGE.load(Relaxed) {
        return "Unavailable on this build";
    }
    ["Normal", "Hide grass", "Hide grass and trees"][FOLIAGE.load(Relaxed) as usize]
}
pub(super) fn cycle_texture() {
    if HAS_DETAIL.load(Relaxed) {
        DETAIL.store((DETAIL.load(Relaxed) + 1) % 3, Relaxed);
    }
}
pub(super) fn cycle_foliage() {
    if HAS_FOLIAGE.load(Relaxed) {
        FOLIAGE.store((FOLIAGE.load(Relaxed) + 1) % 3, Relaxed);
    }
}

fn band(distance: f32, thresholds: &[f32], scale: f32, drop: u8) -> u32 {
    let count = thresholds
        .iter()
        .position(|&threshold| threshold > distance * scale)
        .unwrap_or(thresholds.len());
    3u32.saturating_sub(count as u32)
        .saturating_sub(u32::from(drop))
}
unsafe extern "win64" fn texture_band(
    distance: f32,
    thresholds: *const f32,
    count: u32,
    scale: f32,
) -> u32 {
    // The game passes count readable floats. A zero-length call may pass a null pointer.
    let values = if count == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(thresholds, count as usize) }
    };
    band(distance, values, scale, DETAIL.load(Relaxed))
}

fn hidden(phase: u32, mode: u8) -> bool {
    (phase == 77 && mode >= 1) || (phase == 76 && mode == 2)
}

unsafe extern "win64" fn render_phase(record: *const u8) -> u64 {
    // Layout of this build's render phase record. All other passes keep their callback and arguments.
    let id = unsafe { record.add(0x1c).cast::<u32>().read_unaligned() };
    if hidden(id, FOLIAGE.load(Relaxed)) {
        return 0;
    }
    unsafe {
        let draw = record
            .add(8)
            .cast::<unsafe extern "win64" fn(usize, u32) -> u64>()
            .read_unaligned();
        let context = record.add(0x10).cast::<usize>().read_unaligned();
        let pass = record.add(0x18).cast::<u32>().read_unaligned();
        draw(context, pass)
    }
}

/// Called once during trainer setup on the loader thread before the title starts.
pub(super) unsafe fn install(base: usize, info: &victory_pe::ImageInfo) {
    use windows_sys::Win32::System::{
        Diagnostics::Debug::FlushInstructionCache,
        Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect},
        Threading::GetCurrentProcess,
    };
    if info.timestamp != 1_794_606_036 {
        return;
    }
    const TEXTURE: &[u8] = &[
        0x45, 0x85, 0xc0, 0x74, 0x2c, 0xc5, 0xe2, 0x59, 0xc0, 0x44, 0x89, 0xc0, 0x31, 0xc9, 0xc5,
        0xfa, 0x10, 0x0c, 0x8a, 0xc5, 0xf8, 0x2e, 0xc8, 0x77, 0x14, 0x48, 0xff, 0xc1, 0x48, 0x39,
        0xc8, 0x75, 0xed, 0x48, 0x8d, 0x0d, 0x48, 0x63, 0x23, 0x01, 0x0f, 0xb6, 0x04, 0x08, 0xc3,
        0x89, 0xc8, 0xeb, 0xf0, 0x31, 0xc0, 0xeb, 0xec,
    ];
    const PHASE: &[u8] = &[
        0x8b, 0x51, 0x18, 0x48, 0x8b, 0x41, 0x08, 0x48, 0x8b, 0x49, 0x10, 0x48, 0xff, 0xe0,
    ];
    for (rva, expected, callback, available) in [
        (
            0x4f50520usize,
            TEXTURE,
            texture_band as *const (),
            &HAS_DETAIL,
        ),
        (
            0x43c3890usize,
            PHASE,
            render_phase as *const (),
            &HAS_FOLIAGE,
        ),
    ] {
        if rva + expected.len() > info.size_of_image as usize {
            continue;
        }
        let address = base + rva;
        let mut original = vec![0; expected.len()];
        if !super::read_bytes(address, &mut original) || original != expected {
            continue;
        }
        // The two complete, version-checked leaf functions above can tail-call our equivalent.
        let mut entry = [0u8; 12];
        entry[..2].copy_from_slice(&[0x48, 0xb8]);
        entry[2..10].copy_from_slice(&(callback as usize).to_le_bytes());
        entry[10..].copy_from_slice(&[0xff, 0xe0]);
        unsafe {
            let mut old = 0;
            if VirtualProtect(
                address as *const _,
                entry.len(),
                PAGE_EXECUTE_READWRITE,
                &mut old,
            ) == 0
            {
                continue;
            }
            std::ptr::copy_nonoverlapping(entry.as_ptr(), address as *mut u8, entry.len());
            let mut unused = 0;
            VirtualProtect(address as *const _, entry.len(), old, &mut unused);
            FlushInstructionCache(GetCurrentProcess(), address as *const _, entry.len());
        }
        available.store(true, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texture_bands_and_foliage_modes() {
        assert_eq!(band(0., &[], 1., 0), 3);
        assert_eq!(band(2., &[1., 2., 3.], 1., 0), 1);
        assert_eq!(band(2., &[1., 2., 3.], 1., 2), 0);
        for p in 0..100 {
            assert!(!hidden(p, 0));
            assert_eq!(hidden(p, 1), p == 77);
            assert_eq!(hidden(p, 2), [76, 77].contains(&p));
        }
    }
}
