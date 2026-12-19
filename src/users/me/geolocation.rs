use actix_http::header::HeaderMap;
use isocountry::CountryCode;

/// https://developers.cloudflare.com/network/ip-geolocation/
pub const CF_IPCOUNTRY_HEADER: &str = "CF-IPCountry";

pub fn alpha2_to_numeric(alpha2: &str) -> Option<i32> {
    let alpha2 = alpha2.trim();
    CountryCode::for_alpha2(alpha2)
        .ok()
        .map(|country| country.numeric_id().cast_signed())
}

pub fn country_from_request(headers: &HeaderMap) -> Option<i32> {
    headers
        .get(CF_IPCOUNTRY_HEADER)
        .and_then(|value| value.to_str().ok())
        .and_then(alpha2_to_numeric)
}
