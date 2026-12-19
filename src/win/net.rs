//! The only part that goes online: the weather, from Open-Meteo (free, no
//! account or key). Nothing is sent until a city is set. Each request runs
//! on its own short-lived thread.

use glass_widgets::data::{forecast_path, parse_forecast, parse_place, place_path, Weather};
use glass_widgets::settings::City;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

pub enum Answer {
    /// The place search found this city (or nothing).
    Place { asked: String, city: Option<City>, failed: bool },
    /// A forecast for the city with this name.
    Forecast { city: String, weather: Option<Weather> },
}

struct Handle(*mut core::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// A plain HTTPS GET. Returns the body when the server answers 200.
fn get(host: &str, path: &str) -> Option<String> {
    unsafe {
        let session = Handle(WinHttpOpen(w!("GlassWidgets/1.0"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
        if session.0.is_null() {
            // Windows before 8.1 doesn't know the automatic proxy setting.
            return None;
        }
        let _ = WinHttpSetTimeouts(session.0, 8000, 8000, 10000, 15000);
        let conn = Handle(WinHttpConnect(session.0, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0));
        if conn.0.is_null() {
            return None;
        }
        let req = Handle(WinHttpOpenRequest(conn.0, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
        if req.0.is_null() {
            return None;
        }
        WinHttpSendRequest(req.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut()).ok()?;
        let mut status = 0u32;
        let mut len = 4u32;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut _),
            &mut len,
            std::ptr::null_mut(),
        )
        .ok()?;
        if status != 200 {
            return None;
        }
        let mut body = Vec::new();
        loop {
            let mut avail = 0u32;
            WinHttpQueryDataAvailable(req.0, &mut avail).ok()?;
            if avail == 0 {
                break;
            }
            let start = body.len();
            body.resize(start + avail as usize, 0);
            let mut read = 0u32;
            WinHttpReadData(req.0, body[start..].as_mut_ptr() as *mut _, avail, &mut read).ok()?;
            body.truncate(start + read as usize);
            if read == 0 || body.len() > 1 << 20 {
                break;
            }
        }
        String::from_utf8(body).ok()
    }
}

pub fn find_place(name: &str) -> Answer {
    match get("geocoding-api.open-meteo.com", &place_path(name)) {
        Some(body) => Answer::Place { asked: name.to_string(), city: parse_place(&body), failed: false },
        None => Answer::Place { asked: name.to_string(), city: None, failed: true },
    }
}

pub fn forecast(city: &City, fahrenheit: bool) -> Answer {
    let weather = get("api.open-meteo.com", &forecast_path(city.lat, city.lon, fahrenheit)).and_then(|b| parse_forecast(&b));
    Answer::Forecast { city: city.name.clone(), weather }
}
