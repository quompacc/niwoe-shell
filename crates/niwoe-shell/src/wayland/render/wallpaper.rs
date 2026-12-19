impl NiwoeShell {
    /// Ask for the wallpaper at the desktop's size. Cheap when nothing
    /// changed: the renderer drops a request equal to the last one.
    pub(crate) fn request_wallpaper(&mut self) {
        if !self.desktop_configured {
            return;
        }
        self.wallpaper.request(crate::wallpaper_render::Request {
            path: self.wallpaper_path.clone(),
            mode: self.wallpaper_mode,
            theme_name: self.theme_name.clone(),
            width: self.desktop_width,
            height: self.desktop_height,
            background: self.theme.colors.background,
        });
    }

    /// Put a finished wallpaper on the background surface.
    pub(crate) fn show_wallpaper(&mut self) {
        let Some(frame) = self.wallpaper.take() else {
            return;
        };
        if (frame.width, frame.height) != (self.desktop_width, self.desktop_height) {
            // The desktop was resized meanwhile; a newer request is running.
            return;
        }
        let stride = buffer::shm_buffer_stride(frame.width);
        for attempt in 0..CANVAS_RETRY_ATTEMPTS {
            let Some(buf) = buffer::buffer_for(
                &mut self.pool,
                &mut self.desktop_buffer,
                frame.width,
                frame.height,
                stride,
            ) else {
                warn!("wallpaper buffer unavailable");
                return;
            };
            let Some(canvas) = buf.canvas(&mut self.pool) else {
                // Still held by the compositor: take a fresh buffer.
                self.desktop_buffer = None;
                if attempt + 1 < CANVAS_RETRY_ATTEMPTS {
                    continue;
                }
                warn!("wallpaper canvas unavailable after retry");
                return;
            };
            canvas.copy_from_slice(&frame.pixels);
            if let Err(err) = buf.attach_to(self.desktop_layer.wl_surface()) {
                warn!("wallpaper attach failed: {err}");
                return;
            }
            self.desktop_layer
                .wl_surface()
                .damage_buffer(0, 0, frame.width as i32, frame.height as i32);
            self.desktop_layer.commit();
            info!("wallpaper shown: {}x{}", frame.width, frame.height);
            return;
        }
    }
}
