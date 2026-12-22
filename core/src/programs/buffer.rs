//! Memory that Windows fills in. Every read is checked against its size.

use std::ffi::c_void;

/// A type that is only numbers.
///
/// # Safety
/// Any bytes must make a valid value.
pub(super) unsafe trait Plain: Copy {}

// SAFETY: a number.
unsafe impl Plain for u16 {}
// SAFETY: a number.
unsafe impl Plain for u32 {}
// SAFETY: a number.
unsafe impl Plain for u64 {}
// SAFETY: numbers without gaps.
unsafe impl<const N: usize> Plain for [u64; N] {}

/// Whole `u64`s, because Windows refuses some places that are not aligned like one.
pub(super) struct Buffer(Vec<u64>);

impl Buffer {
    pub fn new(bytes: usize) -> Buffer {
        Buffer(vec![0; bytes.div_ceil(size_of::<u64>())])
    }

    pub fn size(&self) -> usize {
        size_of_val(self.0.as_slice())
    }

    pub fn start(&mut self) -> *mut c_void {
        self.0.as_mut_ptr().cast()
    }

    /// The value that begins `at` bytes from the start.
    pub fn read<T: Plain>(&self, at: usize) -> Option<T> {
        if at.checked_add(size_of::<T>())? > self.size() {
            return None;
        }
        // SAFETY: the value lies inside the buffer, and any bytes make a valid one.
        Some(unsafe { self.0.as_ptr().byte_add(at).cast::<T>().read_unaligned() })
    }

    /// `length` bytes of UTF-16 that begin `at` bytes from the start.
    pub fn units(&self, at: usize, length: usize) -> Option<Vec<u16>> {
        (0..length / 2)
            .map(|unit| self.read(at + unit * 2))
            .collect()
    }

    /// The text of a `UNICODE_STRING` that begins `at` bytes from the start, if Windows put the
    /// text into this buffer too.
    pub fn text(&self, at: usize) -> Option<Vec<u16>> {
        let length: u16 = self.read(at)?;
        if length == 0 {
            return Some(Vec::new());
        }
        let place = usize::try_from(self.read::<u64>(at + 8)?).ok()?;
        let start = self.0.as_ptr() as usize;
        self.units(place.checked_sub(start)?, length.into())
    }
}
