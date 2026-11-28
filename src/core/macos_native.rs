use std::path::Path;

#[cfg(target_os = "macos")]
mod mac {
    use core::ffi::c_void;
    use std::path::Path;

    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    struct CGSize {
        width: f64,
        height: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    struct CGAffineTransform {
        a: f64,
        b: f64,
        c: f64,
        d: f64,
        tx: f64,
        ty: f64,
    }

    const CF_NUMBER_SINT32_TYPE: isize = 3;
    const CF_NUMBER_FLOAT64_TYPE: isize = 6;
    const CG_IMAGE_ALPHA_PREMULTIPLIED_LAST: u32 = 1;
    const CG_IMAGE_BYTE_ORDER_32_BIG: u32 = 4 << 12;
    const CG_INTERPOLATION_HIGH: i32 = 3;
    const CG_PDF_MEDIA_BOX: i32 = 0;
    const CG_PDF_CROP_BOX: i32 = 1;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFBooleanTrue: *const c_void;
        static kCFBooleanFalse: *const c_void;
        static kCFTypeDictionaryKeyCallBacks: c_void;
        static kCFTypeDictionaryValueCallBacks: c_void;

        fn CFRelease(cf: *const c_void);
        fn CFDataCreate(allocator: *const c_void, bytes: *const u8, length: isize)
        -> *const c_void;
        fn CFURLCreateFromFileSystemRepresentation(
            allocator: *const c_void,
            buffer: *const u8,
            buf_len: isize,
            is_directory: u8,
        ) -> *const c_void;
        fn CFDictionaryCreate(
            allocator: *const c_void,
            keys: *const *const c_void,
            values: *const *const c_void,
            num_values: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> *const c_void;
        fn CFDictionaryGetValue(dict: *const c_void, key: *const c_void) -> *const c_void;
        fn CFNumberCreate(
            allocator: *const c_void,
            the_type: isize,
            value_ptr: *const c_void,
        ) -> *const c_void;
        fn CFNumberGetValue(number: *const c_void, the_type: isize, value_ptr: *mut c_void) -> u8;
    }

    #[link(name = "ImageIO", kind = "framework")]
    unsafe extern "C" {
        static kCGImagePropertyPixelWidth: *const c_void;
        static kCGImagePropertyPixelHeight: *const c_void;
        static kCGImagePropertyOrientation: *const c_void;
        static kCGImageSourceShouldCache: *const c_void;
        static kCGImageSourceShouldCacheImmediately: *const c_void;
        static kCGImageSourceShouldAllowFloat: *const c_void;
        static kCGImageSourceCreateThumbnailFromImageAlways: *const c_void;
        static kCGImageSourceCreateThumbnailWithTransform: *const c_void;
        static kCGImageSourceThumbnailMaxPixelSize: *const c_void;

        fn CGImageSourceCreateWithURL(url: *const c_void, options: *const c_void) -> *const c_void;
        fn CGImageSourceCreateWithData(
            data: *const c_void,
            options: *const c_void,
        ) -> *const c_void;
        fn CGImageSourceCopyPropertiesAtIndex(
            isrc: *const c_void,
            index: usize,
            options: *const c_void,
        ) -> *const c_void;
        fn CGImageSourceCreateImageAtIndex(
            isrc: *const c_void,
            index: usize,
            options: *const c_void,
        ) -> *const c_void;
        fn CGImageSourceCreateThumbnailAtIndex(
            isrc: *const c_void,
            index: usize,
            options: *const c_void,
        ) -> *const c_void;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGImageGetWidth(image: *const c_void) -> usize;
        fn CGImageGetHeight(image: *const c_void) -> usize;
        fn CGImageRelease(image: *const c_void);
        fn CGColorSpaceCreateDeviceRGB() -> *const c_void;
        fn CGBitmapContextCreate(
            data: *mut u8,
            width: usize,
            height: usize,
            bits_per_component: usize,
            bytes_per_row: usize,
            space: *const c_void,
            bitmap_info: u32,
        ) -> *const c_void;
        fn CGContextDrawImage(c: *const c_void, rect: CGRect, image: *const c_void);
        fn CGContextSetRGBFillColor(c: *const c_void, r: f64, g: f64, b: f64, a: f64);
        fn CGContextFillRect(c: *const c_void, rect: CGRect);
        fn CGContextSetInterpolationQuality(c: *const c_void, quality: i32);
        fn CGContextScaleCTM(c: *const c_void, sx: f64, sy: f64);
        fn CGContextTranslateCTM(c: *const c_void, tx: f64, ty: f64);
        fn CGContextRotateCTM(c: *const c_void, angle: f64);
        fn CGContextConcatCTM(c: *const c_void, transform: CGAffineTransform);
        fn CGPDFDocumentCreateWithURL(url: *const c_void) -> *const c_void;
        fn CGPDFDocumentRelease(doc: *const c_void);
        fn CGPDFDocumentGetNumberOfPages(doc: *const c_void) -> usize;
        fn CGPDFDocumentGetPage(doc: *const c_void, page_number: usize) -> *const c_void;
        fn CGPDFPageGetBoxRect(page: *const c_void, box_type: i32) -> CGRect;
        fn CGPDFPageGetRotationAngle(page: *const c_void) -> i32;
        fn CGPDFPageGetDrawingTransform(
            page: *const c_void,
            box_type: i32,
            rect: CGRect,
            rotate: i32,
            preserve_aspect_ratio: bool,
        ) -> CGAffineTransform;
        fn CGContextDrawPDFPage(c: *const c_void, page: *const c_void);
    }

    struct CfRef(*const c_void);
    impl Drop for CfRef {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) };
            }
        }
    }

    struct CgImageRef(*const c_void);
    impl Drop for CgImageRef {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CGImageRelease(self.0) };
            }
        }
    }

    fn cf_url_from_path(path: &Path) -> Option<CfRef> {
        let bytes = path.as_os_str().as_encoded_bytes();
        let url = unsafe {
            CFURLCreateFromFileSystemRepresentation(
                std::ptr::null(),
                bytes.as_ptr(),
                bytes.len() as isize,
                0,
            )
        };
        if url.is_null() {
            None
        } else {
            Some(CfRef(url))
        }
    }

    fn source_options() -> CfRef {
        unsafe {
            let keys = [kCGImageSourceShouldCache];
            let vals = [kCFBooleanFalse];
            CfRef(CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                vals.as_ptr(),
                1,
                &kCFTypeDictionaryKeyCallBacks as *const c_void,
                &kCFTypeDictionaryValueCallBacks as *const c_void,
            ))
        }
    }

    fn decode_options() -> CfRef {
        unsafe {
            let keys = [
                kCGImageSourceShouldCacheImmediately,
                kCGImageSourceShouldAllowFloat,
                kCGImageSourceShouldCache,
            ];
            let vals = [kCFBooleanTrue, kCFBooleanFalse, kCFBooleanFalse];
            CfRef(CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                vals.as_ptr(),
                3,
                &kCFTypeDictionaryKeyCallBacks as *const c_void,
                &kCFTypeDictionaryValueCallBacks as *const c_void,
            ))
        }
    }

    fn source_from_path(path: &Path) -> Option<CfRef> {
        let url = cf_url_from_path(path)?;
        let opts = source_options();
        let src = unsafe { CGImageSourceCreateWithURL(url.0, opts.0) };
        if src.is_null() {
            None
        } else {
            Some(CfRef(src))
        }
    }

    fn source_from_bytes(bytes: &[u8]) -> Option<CfRef> {
        let cf_data =
            unsafe { CFDataCreate(std::ptr::null(), bytes.as_ptr(), bytes.len() as isize) };
        if cf_data.is_null() {
            return None;
        }
        let cf_data = CfRef(cf_data);
        let opts = source_options();
        let src = unsafe { CGImageSourceCreateWithData(cf_data.0, opts.0) };
        if src.is_null() {
            None
        } else {
            Some(CfRef(src))
        }
    }

    fn props_at_0(src: *const c_void) -> Option<(f32, f32, i32)> {
        let dict = unsafe { CGImageSourceCopyPropertiesAtIndex(src, 0, std::ptr::null()) };
        if dict.is_null() {
            return None;
        }
        let dict = CfRef(dict);
        unsafe {
            let w_num = CFDictionaryGetValue(dict.0, kCGImagePropertyPixelWidth);
            let h_num = CFDictionaryGetValue(dict.0, kCGImagePropertyPixelHeight);
            if w_num.is_null() || h_num.is_null() {
                return None;
            }
            let mut w = 0.0f64;
            let mut h = 0.0f64;
            if CFNumberGetValue(w_num, CF_NUMBER_FLOAT64_TYPE, (&raw mut w).cast()) == 0
                || CFNumberGetValue(h_num, CF_NUMBER_FLOAT64_TYPE, (&raw mut h).cast()) == 0
            {
                return None;
            }
            if w <= 0.0 || h <= 0.0 {
                return None;
            }
            let mut orientation = 1i32;
            let o_num = CFDictionaryGetValue(dict.0, kCGImagePropertyOrientation);
            if !o_num.is_null() {
                let _ =
                    CFNumberGetValue(o_num, CF_NUMBER_SINT32_TYPE, (&raw mut orientation).cast());
            }
            Some((w as f32, h as f32, orientation))
        }
    }

    pub fn pixel_size_path(path: &Path) -> Option<[f32; 2]> {
        let src = source_from_path(path)?;
        let (w, h, orient) = props_at_0(src.0)?;
        Some(if orient >= 5 { [h, w] } else { [w, h] })
    }

    pub fn pixel_size_bytes(bytes: &[u8]) -> Option<[f32; 2]> {
        let src = source_from_bytes(bytes)?;
        let (w, h, orient) = props_at_0(src.0)?;
        Some(if orient >= 5 { [h, w] } else { [w, h] })
    }

    fn cg_image_to_rgba(image: *const c_void, orientation: i32) -> Option<(u32, u32, Vec<u8>)> {
        let raw_w = unsafe { CGImageGetWidth(image) };
        let raw_h = unsafe { CGImageGetHeight(image) };
        if raw_w == 0 || raw_h == 0 {
            return None;
        }
        let (dst_w, dst_h) = if orientation >= 5 {
            (raw_h, raw_w)
        } else {
            (raw_w, raw_h)
        };
        let max_side = 8192usize;
        let (out_w, out_h) = if dst_w > max_side || dst_h > max_side {
            let scale = (max_side as f64 / dst_w as f64).min(max_side as f64 / dst_h as f64);
            (
                ((dst_w as f64 * scale).round() as usize).max(1),
                ((dst_h as f64 * scale).round() as usize).max(1),
            )
        } else {
            (dst_w, dst_h)
        };

        let bytes_per_row = out_w.checked_mul(4)?;
        let mut rgba = vec![0u8; bytes_per_row.checked_mul(out_h)?];
        let space = unsafe { CGColorSpaceCreateDeviceRGB() };
        if space.is_null() {
            return None;
        }
        let space = CfRef(space);

        let ctx = unsafe {
            CGBitmapContextCreate(
                rgba.as_mut_ptr(),
                out_w,
                out_h,
                8,
                bytes_per_row,
                space.0,
                CG_IMAGE_ALPHA_PREMULTIPLIED_LAST | CG_IMAGE_BYTE_ORDER_32_BIG,
            )
        };
        if ctx.is_null() {
            return None;
        }
        let ctx = CfRef(ctx);

        unsafe {
            CGContextSetInterpolationQuality(ctx.0, CG_INTERPOLATION_HIGH);
            let fw = out_w as f64;
            let fh = out_h as f64;
            // Apply EXIF orientation transform so pixels come out upright.
            match orientation {
                2 => {
                    CGContextTranslateCTM(ctx.0, fw, 0.0);
                    CGContextScaleCTM(ctx.0, -1.0, 1.0);
                }
                3 => {
                    CGContextTranslateCTM(ctx.0, fw, fh);
                    CGContextRotateCTM(ctx.0, std::f64::consts::PI);
                }
                4 => {
                    CGContextTranslateCTM(ctx.0, 0.0, fh);
                    CGContextScaleCTM(ctx.0, 1.0, -1.0);
                }
                5 => {
                    CGContextTranslateCTM(ctx.0, fw, 0.0);
                    CGContextRotateCTM(ctx.0, std::f64::consts::FRAC_PI_2);
                    CGContextTranslateCTM(ctx.0, fh, 0.0);
                    CGContextScaleCTM(ctx.0, -1.0, 1.0);
                }
                6 => {
                    CGContextTranslateCTM(ctx.0, 0.0, fh);
                    CGContextRotateCTM(ctx.0, -std::f64::consts::FRAC_PI_2);
                }
                7 => {
                    CGContextTranslateCTM(ctx.0, 0.0, fh);
                    CGContextRotateCTM(ctx.0, -std::f64::consts::FRAC_PI_2);
                    CGContextTranslateCTM(ctx.0, fh, 0.0);
                    CGContextScaleCTM(ctx.0, -1.0, 1.0);
                }
                8 => {
                    CGContextTranslateCTM(ctx.0, fw, 0.0);
                    CGContextRotateCTM(ctx.0, std::f64::consts::FRAC_PI_2);
                }
                _ => {}
            }
            let draw_rect = if orientation >= 5 {
                CGRect {
                    origin: CGPoint { x: 0.0, y: 0.0 },
                    size: CGSize {
                        width: fh,
                        height: fw,
                    },
                }
            } else {
                CGRect {
                    origin: CGPoint { x: 0.0, y: 0.0 },
                    size: CGSize {
                        width: fw,
                        height: fh,
                    },
                }
            };
            CGContextDrawImage(ctx.0, draw_rect, image);
        }

        unpremultiply_rgba(&mut rgba);
        Some((out_w as u32, out_h as u32, rgba))
    }

    pub fn unpremultiply_rgba(rgba: &mut [u8]) {
        for px in rgba.chunks_exact_mut(4) {
            let a = px[3];
            if a > 0 && a < 255 {
                let a16 = a as u16;
                px[0] = ((px[0] as u16 * 255 + a16 / 2) / a16).min(255) as u8;
                px[1] = ((px[1] as u16 * 255 + a16 / 2) / a16).min(255) as u8;
                px[2] = ((px[2] as u16 * 255 + a16 / 2) / a16).min(255) as u8;
            }
        }
    }

    pub fn decode_path(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
        let src = source_from_path(path)?;
        let orient = props_at_0(src.0).map(|p| p.2).unwrap_or(1);
        let opts = decode_options();
        let img = unsafe { CGImageSourceCreateImageAtIndex(src.0, 0, opts.0) };
        if img.is_null() {
            return None;
        }
        let img = CgImageRef(img);
        cg_image_to_rgba(img.0, orient)
    }

    pub fn decode_bytes(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        let src = source_from_bytes(bytes)?;
        let orient = props_at_0(src.0).map(|p| p.2).unwrap_or(1);
        let opts = decode_options();
        let img = unsafe { CGImageSourceCreateImageAtIndex(src.0, 0, opts.0) };
        if img.is_null() {
            return None;
        }
        let img = CgImageRef(img);
        cg_image_to_rgba(img.0, orient)
    }

    fn thumbnail_from_source(src: *const c_void, max_pixel: u32) -> Option<(u32, u32, Vec<u8>)> {
        let px = max_pixel.max(64) as i32;
        let num = unsafe {
            CFNumberCreate(
                std::ptr::null(),
                CF_NUMBER_SINT32_TYPE,
                (&raw const px).cast(),
            )
        };
        if num.is_null() {
            return None;
        }
        let num = CfRef(num);
        let opts = unsafe {
            let keys = [
                kCGImageSourceCreateThumbnailFromImageAlways,
                kCGImageSourceCreateThumbnailWithTransform,
                kCGImageSourceThumbnailMaxPixelSize,
                kCGImageSourceShouldCacheImmediately,
                kCGImageSourceShouldAllowFloat,
            ];
            let vals = [
                kCFBooleanTrue,
                kCFBooleanTrue,
                num.0,
                kCFBooleanTrue,
                kCFBooleanFalse,
            ];
            CfRef(CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                vals.as_ptr(),
                5,
                &kCFTypeDictionaryKeyCallBacks as *const c_void,
                &kCFTypeDictionaryValueCallBacks as *const c_void,
            ))
        };
        let img = unsafe { CGImageSourceCreateThumbnailAtIndex(src, 0, opts.0) };
        if img.is_null() {
            return None;
        }
        let img = CgImageRef(img);
        // ThumbnailWithTransform already applied EXIF orientation.
        cg_image_to_rgba(img.0, 1)
    }

    pub fn thumbnail_path(path: &Path, max_pixel: u32) -> Option<(u32, u32, Vec<u8>)> {
        let src = source_from_path(path)?;
        thumbnail_from_source(src.0, max_pixel)
    }

    pub fn thumbnail_bytes(bytes: &[u8], max_pixel: u32) -> Option<(u32, u32, Vec<u8>)> {
        let src = source_from_bytes(bytes)?;
        thumbnail_from_source(src.0, max_pixel)
    }

    // MARK: - PDF

    pub fn pdf_page_count(path: &Path) -> usize {
        let Some(url) = cf_url_from_path(path) else {
            return 0;
        };
        let doc = unsafe { CGPDFDocumentCreateWithURL(url.0) };
        if doc.is_null() {
            return 0;
        }
        let count = unsafe { CGPDFDocumentGetNumberOfPages(doc) };
        unsafe { CGPDFDocumentRelease(doc) };
        count
    }

    fn pdf_box_and_size(page: *const c_void) -> (i32, [f32; 2]) {
        let mut box_type = CG_PDF_CROP_BOX;
        let mut box_rect = unsafe { CGPDFPageGetBoxRect(page, CG_PDF_CROP_BOX) };
        if box_rect.size.width <= 0.0 || box_rect.size.height <= 0.0 {
            box_type = CG_PDF_MEDIA_BOX;
            box_rect = unsafe { CGPDFPageGetBoxRect(page, CG_PDF_MEDIA_BOX) };
        }
        if box_rect.size.width <= 0.0 || box_rect.size.height <= 0.0 {
            return (box_type, [595.0, 842.0]);
        }
        let angle = unsafe { CGPDFPageGetRotationAngle(page) }.rem_euclid(360);
        let size = if angle == 90 || angle == 270 {
            [box_rect.size.height as f32, box_rect.size.width as f32]
        } else {
            [box_rect.size.width as f32, box_rect.size.height as f32]
        };
        (box_type, size)
    }

    fn pdf_upright_size(page: *const c_void) -> [f32; 2] {
        pdf_box_and_size(page).1
    }

    pub fn pdf_page_size(path: &Path, page_index: usize) -> Option<[f32; 2]> {
        let url = cf_url_from_path(path)?;
        let doc = unsafe { CGPDFDocumentCreateWithURL(url.0) };
        if doc.is_null() {
            return None;
        }
        let page = unsafe { CGPDFDocumentGetPage(doc, page_index + 1) };
        let res = if page.is_null() {
            None
        } else {
            Some(pdf_upright_size(page))
        };
        unsafe { CGPDFDocumentRelease(doc) };
        res
    }

    pub fn pdf_render(
        path: &Path,
        page_index: usize,
        target_long_edge: f64,
        scale_min: f64,
        scale_max: f64,
    ) -> Option<(u32, u32, Vec<u8>)> {
        let url = cf_url_from_path(path)?;
        let doc = unsafe { CGPDFDocumentCreateWithURL(url.0) };
        if doc.is_null() {
            return None;
        }
        let page = unsafe { CGPDFDocumentGetPage(doc, page_index + 1) };
        if page.is_null() {
            unsafe { CGPDFDocumentRelease(doc) };
            return None;
        }

        let (box_type, size) = pdf_box_and_size(page);
        let long_edge = (size[0] as f64).max(size[1] as f64);
        if long_edge <= 0.0 {
            unsafe { CGPDFDocumentRelease(doc) };
            return None;
        }

        let scale = (target_long_edge / long_edge).clamp(scale_min, scale_max);
        let pw = ((size[0] as f64 * scale).round() as usize).clamp(1, 8192);
        let ph = ((size[1] as f64 * scale).round() as usize).clamp(1, 8192);
        let bpr = pw * 4;
        let mut rgba = vec![0u8; bpr * ph];

        let space = unsafe { CGColorSpaceCreateDeviceRGB() };
        if space.is_null() {
            unsafe { CGPDFDocumentRelease(doc) };
            return None;
        }
        let space = CfRef(space);

        let ctx = unsafe {
            CGBitmapContextCreate(
                rgba.as_mut_ptr(),
                pw,
                ph,
                8,
                bpr,
                space.0,
                CG_IMAGE_ALPHA_PREMULTIPLIED_LAST | CG_IMAGE_BYTE_ORDER_32_BIG,
            )
        };
        if ctx.is_null() {
            unsafe { CGPDFDocumentRelease(doc) };
            return None;
        }
        let ctx = CfRef(ctx);

        unsafe {
            CGContextSetRGBFillColor(ctx.0, 1.0, 1.0, 1.0, 1.0);
            CGContextFillRect(
                ctx.0,
                CGRect {
                    origin: CGPoint { x: 0.0, y: 0.0 },
                    size: CGSize {
                        width: pw as f64,
                        height: ph as f64,
                    },
                },
            );
            CGContextSetInterpolationQuality(ctx.0, CG_INTERPOLATION_HIGH);

            let points_rect = CGRect {
                origin: CGPoint { x: 0.0, y: 0.0 },
                size: CGSize {
                    width: size[0] as f64,
                    height: size[1] as f64,
                },
            };
            let page_transform = CGPDFPageGetDrawingTransform(page, box_type, points_rect, 0, true);
            CGContextScaleCTM(
                ctx.0,
                pw as f64 / size[0] as f64,
                ph as f64 / size[1] as f64,
            );
            CGContextConcatCTM(ctx.0, page_transform);
            CGContextDrawPDFPage(ctx.0, page);
            CGPDFDocumentRelease(doc);
        }

        unpremultiply_rgba(&mut rgba);
        Some((pw as u32, ph as u32, rgba))
    }

    pub fn preferred_languages() -> Option<Vec<String>> {
        // Query `defaults read -g AppleLanguages` if needed or NSLocale via ProcessInfo.
        // Fast pure-Foundation C-API: CFLocaleCopyPreferredLanguages()!
        #[link(name = "CoreFoundation", kind = "framework")]
        unsafe extern "C" {
            fn CFLocaleCopyPreferredLanguages() -> *const c_void;
            fn CFArrayGetCount(array: *const c_void) -> isize;
            fn CFArrayGetValueAtIndex(array: *const c_void, idx: isize) -> *const c_void;
            fn CFStringGetCString(
                string: *const c_void,
                buffer: *mut i8,
                buffer_size: isize,
                encoding: u32,
            ) -> u8;
        }
        const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
        let arr = unsafe { CFLocaleCopyPreferredLanguages() };
        if arr.is_null() {
            return None;
        }
        let arr = CfRef(arr);
        let count = unsafe { CFArrayGetCount(arr.0) };
        let mut out = Vec::with_capacity(count.max(0) as usize);
        let mut buf = [0i8; 64];
        for i in 0..count {
            let item = unsafe { CFArrayGetValueAtIndex(arr.0, i) };
            if item.is_null() {
                continue;
            }
            let ok = unsafe {
                CFStringGetCString(
                    item,
                    buf.as_mut_ptr(),
                    buf.len() as isize,
                    K_CF_STRING_ENCODING_UTF8,
                )
            };
            if ok != 0 {
                let cstr = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) };
                if let Ok(s) = cstr.to_str() {
                    out.push(s.to_owned());
                }
            }
        }
        Some(out)
    }
}

pub fn preferred_languages() -> Option<Vec<String>> {
    #[cfg(target_os = "macos")]
    {
        mac::preferred_languages()
    }
    #[cfg(not(target_os = "macos"))]
    {
        non_mac::preferred_languages()
    }
}

pub fn pixel_size_path(path: &Path) -> Option<[f32; 2]> {
    #[cfg(target_os = "macos")]
    if let Some(sz) = mac::pixel_size_path(path) {
        return Some(sz);
    }
    if let Ok(reader) = image::ImageReader::open(path)
        && let Ok((w, h)) = reader.into_dimensions()
        && w > 0
        && h > 0
    {
        return Some([w as f32, h as f32]);
    }
    None
}

pub fn pixel_size_bytes(bytes: &[u8]) -> Option<[f32; 2]> {
    #[cfg(target_os = "macos")]
    if let Some(sz) = mac::pixel_size_bytes(bytes) {
        return Some(sz);
    }
    if let Ok(reader) = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()
        && let Ok((w, h)) = reader.into_dimensions()
        && w > 0
        && h > 0
    {
        return Some([w as f32, h as f32]);
    }
    None
}

pub fn decode_path(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(target_os = "macos")]
    if let Some(res) = mac::decode_path(path) {
        return Some(res);
    }
    let dyn_img = image::open(path).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some((w, h, rgba.into_raw()))
}

pub fn decode_bytes(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(target_os = "macos")]
    if let Some(res) = mac::decode_bytes(bytes) {
        return Some(res);
    }
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some((w, h, rgba.into_raw()))
}

pub fn thumbnail_path(path: &Path, max_pixel: u32) -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(target_os = "macos")]
    if let Some(res) = mac::thumbnail_path(path, max_pixel) {
        return Some(res);
    }
    let dyn_img = image::open(path).ok()?;
    let thumb = dyn_img.thumbnail(max_pixel.max(64), max_pixel.max(64));
    let rgba = thumb.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some((w, h, rgba.into_raw()))
}

pub fn thumbnail_bytes(bytes: &[u8], max_pixel: u32) -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(target_os = "macos")]
    if let Some(res) = mac::thumbnail_bytes(bytes, max_pixel) {
        return Some(res);
    }
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let thumb = dyn_img.thumbnail(max_pixel.max(64), max_pixel.max(64));
    let rgba = thumb.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some((w, h, rgba.into_raw()))
}

pub fn pdf_page_count(path: &Path) -> usize {
    #[cfg(target_os = "macos")]
    {
        mac::pdf_page_count(path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        non_mac::pdf_page_count(path)
    }
}

pub fn pdf_page_size(path: &Path, page_index: usize) -> Option<[f32; 2]> {
    #[cfg(target_os = "macos")]
    {
        mac::pdf_page_size(path, page_index)
    }
    #[cfg(not(target_os = "macos"))]
    {
        non_mac::pdf_page_size(path, page_index)
    }
}

pub fn pdf_page_image(
    path: &Path,
    page_index: usize,
    quality: crate::models::PageRenderQuality,
) -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(target_os = "macos")]
    {
        match quality {
            crate::models::PageRenderQuality::Standard => {
                mac::pdf_render(path, page_index, 2200.0, 2.0, 4.0)
            }
            crate::models::PageRenderQuality::High => {
                mac::pdf_render(path, page_index, 4400.0, 4.0, 6.0)
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        match quality {
            crate::models::PageRenderQuality::Standard => {
                non_mac::pdf_render(path, page_index, 2200.0, 2.0, 4.0)
            }
            crate::models::PageRenderQuality::High => {
                non_mac::pdf_render(path, page_index, 4400.0, 4.0, 6.0)
            }
        }
    }
}

pub fn pdf_page_thumbnail(
    path: &Path,
    page_index: usize,
    max_pixel: u32,
) -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(target_os = "macos")]
    {
        mac::pdf_render(path, page_index, max_pixel.max(64) as f64, 0.1, 4.0)
    }
    #[cfg(not(target_os = "macos"))]
    {
        non_mac::pdf_render(path, page_index, max_pixel.max(64) as f64, 0.1, 4.0)
    }
}

#[cfg(not(target_os = "macos"))]
mod non_mac {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    use hayro::vello_cpu::color::palette::css::WHITE;
    use hayro::vello_cpu::peniko::ImageAlphaType;
    use hayro::{PixmapSettings, RenderCache, RenderSettings};
    use std::path::Path;
    use std::sync::Arc;

    pub fn preferred_languages() -> Option<Vec<String>> {
        let mut langs = Vec::new();
        #[cfg(target_os = "windows")]
        {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetUserDefaultLocaleName(lp_locale_name: *mut u16, cch_locale_name: i32) -> i32;
            }
            let mut buf = [0u16; 85];
            let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
            if len > 1 {
                let s = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
                if !s.is_empty() {
                    langs.push(s);
                }
            }
        }
        for key in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(key) {
                for part in val.split(':') {
                    let clean = part.split('.').next().unwrap_or(part).trim();
                    if !clean.is_empty() && clean != "C" && clean != "POSIX" {
                        langs.push(clean.to_owned());
                    }
                }
            }
        }
        if langs.is_empty() { None } else { Some(langs) }
    }

    fn load_pdf(path: &Path) -> Option<Pdf> {
        let bytes = std::fs::read(path).ok()?;
        Pdf::new(Arc::new(bytes)).ok()
    }

    pub fn pdf_page_count(path: &Path) -> usize {
        load_pdf(path).map_or(0, |pdf| pdf.pages().len())
    }

    pub fn pdf_page_size(path: &Path, page_index: usize) -> Option<[f32; 2]> {
        let pdf = load_pdf(path)?;
        let page = pdf.pages().get(page_index)?;
        let (w, h) = page.render_dimensions();
        Some([w.max(1.0), h.max(1.0)])
    }

    pub fn pdf_render(
        path: &Path,
        page_index: usize,
        target_max_pixel: f64,
        min_scale: f64,
        max_scale: f64,
    ) -> Option<(u32, u32, Vec<u8>)> {
        let pdf = load_pdf(path)?;
        let page = pdf.pages().get(page_index)?;
        let (pw, ph) = page.render_dimensions();
        let max_side = f64::from(pw.max(ph)).max(1.0);
        let mut scale = (target_max_pixel / max_side).clamp(min_scale, max_scale);
        let max_safe_scale = f64::from(u16::MAX - 1) / max_side;
        if scale > max_safe_scale {
            scale = max_safe_scale;
        }
        let min_safe_scale = 1.0 / f64::from(pw.min(ph)).max(1.0);
        if scale < min_safe_scale {
            scale = min_safe_scale;
        }
        let cache = RenderCache::new();
        let pixmap = hayro::render(
            page,
            &cache,
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale as f32,
                y_scale: scale as f32,
                bg_color: WHITE,
            },
        );
        let w = pixmap.width() as u32;
        let h = pixmap.height() as u32;
        if w == 0 || h == 0 {
            return None;
        }
        Some((w, h, pixmap.take_rgba8(ImageAlphaType::Alpha)))
    }
}
