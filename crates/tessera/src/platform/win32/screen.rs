// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The pixels a part of the desktop shows now, copied with GDI.

use anyhow::{Result, bail};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap,
    CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
    SRCCOPY, SelectObject,
};

use super::ScreenRect;

/// What the desktop shows at `frame`, in physical pixels: its rows from the
/// top, a pixel being blue, green, red and a byte that says nothing.
pub fn copy_screen(frame: ScreenRect) -> Result<Vec<u8>> {
    let (left, top) = (frame.left, frame.top);
    let (width, height) = (frame.right - left, frame.bottom - top);
    if width <= 0 || height <= 0 {
        bail!("there is nothing of the screen to copy");
    }
    let mut bgra = vec![0_u8; width as usize * height as usize * 4];
    // SAFETY: every object made here is selected out and deleted, and the
    // device context of the screen released, before returning; the
    // buffer has the size of the bitmap described to GetDIBits.
    let copied = unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let before = SelectObject(memory, bitmap.into());
        // Layered windows, such as Tessera's own, are copied as well.
        let blitted = BitBlt(
            memory,
            0,
            0,
            width,
            height,
            Some(screen),
            left,
            top,
            SRCCOPY | CAPTUREBLT,
        );
        SelectObject(memory, before);
        let mut header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Negative for rows from the top down.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let rows = match blitted {
            Ok(()) => GetDIBits(
                memory,
                bitmap,
                0,
                height as u32,
                Some(bgra.as_mut_ptr().cast()),
                &raw mut header,
                DIB_RGB_COLORS,
            ),
            Err(_) => 0,
        };
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        rows
    };
    if copied != height {
        bail!("the screen could not be copied");
    }
    Ok(bgra)
}
