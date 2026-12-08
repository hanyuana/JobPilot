use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::http_client::BackgroundHttpClient;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AmapCommuteRequest {
    pub request_id: String,
    pub api_key: String,
    /// Origin coordinates `"lng,lat"` or street address
    pub origin: String,
    /// Destination job address (or `"lng,lat"`)
    pub destination: String,
    /// Optional city name to improve geocoding accuracy
    #[serde(default)]
    pub city: Option<String>,
    /// Travel mode: `"transit"` (default), `"driving"`, `"straight"`
    #[serde(default = "default_travel_mode")]
    pub mode: String,
}

fn default_travel_mode() -> String {
    "transit".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AmapCommuteResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub straight_km: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commute_minutes: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_km: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Parses `"lng,lat"` coordinate pair.
pub fn parse_lng_lat(raw: &str) -> Option<(f64, f64)> {
    let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
    if parts.len() != 2 {
        return None;
    }
    let lng: f64 = parts[0].parse().ok()?;
    let lat: f64 = parts[1].parse().ok()?;
    if (-180.0..=180.0).contains(&lng) && (-90.0..=90.0).contains(&lat) {
        Some((lng, lat))
    } else {
        None
    }
}

/// Computes straight-line distance in kilometers between two `(lng, lat)` points using Haversine.
pub fn haversine_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    const EARTH_RADIUS_KM: f64 = 6371.0;
    let d_lat = (b.1 - a.1).to_radians();
    let d_lng = (b.0 - a.0).to_radians();
    let lat1 = a.1.to_radians();
    let lat2 = b.1.to_radians();
    let h = (d_lat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (d_lng / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * h.sqrt().asin()
}

/// Native Rust Amap (高德地图) geocoding & commute calculator with in-memory coordinate cache.
#[derive(Clone, Debug, Default)]
pub struct AmapService {
    geo_cache: Arc<Mutex<HashMap<String, (f64, f64)>>>,
}

impl AmapService {
    pub fn new() -> Self {
        Self::default()
    }

    fn resolve_coords(
        &self,
        http_client: &BackgroundHttpClient,
        api_key: &str,
        input: &str,
        city: Option<&str>,
    ) -> Result<(f64, f64)> {
        if let Some(coords) = parse_lng_lat(input) {
            return Ok(coords);
        }
        let cache_key = format!("{}|{}", city.unwrap_or(""), input.trim());
        if let Some(cached) = self.geo_cache.lock().get(&cache_key).copied() {
            return Ok(cached);
        }

        let mut url = format!(
            "https://restapi.amap.com/v3/geocode/geo?key={}&address={}",
            url::form_urlencoded::byte_serialize(api_key.trim().as_bytes()).collect::<String>(),
            url::form_urlencoded::byte_serialize(input.trim().as_bytes()).collect::<String>()
        );
        if let Some(c) = city.filter(|s| !s.trim().is_empty()) {
            url.push_str("&city=");
            url.push_str(
                &url::form_urlencoded::byte_serialize(c.trim().as_bytes()).collect::<String>(),
            );
        }

        let client = http_client.client_for_url(&url);
        let resp: Value = client
            .get(&url)
            .timeout(Duration::from_secs(10))
            .send()?
            .json()?;

        if resp["status"].as_str() != Some("1") {
            let info = resp["info"].as_str().unwrap_or("高德地理编码失败");
            return Err(anyhow!("{info}"));
        }

        let loc_str = resp["geocodes"][0]["location"]
            .as_str()
            .ok_or_else(|| anyhow!("未找到地址坐标: {input}"))?;
        let coords =
            parse_lng_lat(loc_str).ok_or_else(|| anyhow!("无效的高德坐标格式: {loc_str}"))?;
        self.geo_cache.lock().insert(cache_key, coords);
        Ok(coords)
    }

    pub fn evaluate_commute(
        &self,
        http_client: &BackgroundHttpClient,
        req: &AmapCommuteRequest,
    ) -> AmapCommuteResult {
        if req.api_key.trim().is_empty() {
            return AmapCommuteResult {
                ok: false,
                straight_km: None,
                commute_minutes: None,
                route_km: None,
                error: Some("请先填写高德地图 Web 服务 Key".to_string()),
            };
        }
        let orig = match self.resolve_coords(
            http_client,
            &req.api_key,
            &req.origin,
            req.city.as_deref(),
        ) {
            Ok(c) => c,
            Err(err) => {
                return AmapCommuteResult {
                    ok: false,
                    straight_km: None,
                    commute_minutes: None,
                    route_km: None,
                    error: Some(format!("起点解析失败: {err}")),
                };
            }
        };
        let dest = match self.resolve_coords(
            http_client,
            &req.api_key,
            &req.destination,
            req.city.as_deref(),
        ) {
            Ok(c) => c,
            Err(err) => {
                return AmapCommuteResult {
                    ok: false,
                    straight_km: None,
                    commute_minutes: None,
                    route_km: None,
                    error: Some(format!("工作地址解析失败: {err}")),
                };
            }
        };

        let straight = (haversine_km(orig, dest) * 10.0).round() / 10.0;
        if req.mode.eq_ignore_ascii_case("straight") {
            return AmapCommuteResult {
                ok: true,
                straight_km: Some(straight),
                commute_minutes: None,
                route_km: None,
                error: None,
            };
        }

        let origin_str = format!("{:.6},{:.6}", orig.0, orig.1);
        let dest_str = format!("{:.6},{:.6}", dest.0, dest.1);
        let key_enc: String =
            url::form_urlencoded::byte_serialize(req.api_key.trim().as_bytes()).collect();

        let (route_url, is_driving) = if req.mode.eq_ignore_ascii_case("driving") {
            (
                format!(
                    "https://restapi.amap.com/v3/direction/driving?key={key_enc}&origin={origin_str}&destination={dest_str}&strategy=0"
                ),
                true,
            )
        } else {
            let city_param = req
                .city
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("北京");
            let city_enc: String =
                url::form_urlencoded::byte_serialize(city_param.trim().as_bytes()).collect();
            (
                format!(
                    "https://restapi.amap.com/v3/direction/transit/integrated?key={key_enc}&origin={origin_str}&destination={dest_str}&city={city_enc}"
                ),
                false,
            )
        };

        let client = http_client.client_for_url(&route_url);
        let Ok(resp) = client
            .get(&route_url)
            .timeout(Duration::from_secs(10))
            .send()
            .and_then(|r| r.json::<Value>())
        else {
            return AmapCommuteResult {
                ok: true,
                straight_km: Some(straight),
                commute_minutes: None,
                route_km: None,
                error: None,
            };
        };

        let (dur_sec, dist_m) = if is_driving {
            let path = &resp["route"]["paths"][0];
            (
                path["duration"].as_str().and_then(|s| s.parse::<f64>().ok()),
                path["distance"].as_str().and_then(|s| s.parse::<f64>().ok()),
            )
        } else {
            let transit = &resp["route"]["transits"][0];
            (
                transit["duration"].as_str().and_then(|s| s.parse::<f64>().ok()),
                transit["distance"].as_str().and_then(|s| s.parse::<f64>().ok()),
            )
        };

        AmapCommuteResult {
            ok: true,
            straight_km: Some(straight),
            commute_minutes: dur_sec.map(|s| (s / 60.0).round() as u32),
            route_km: dist_m.map(|m| ((m / 1000.0) * 10.0).round() / 10.0),
            error: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_lng_lat_and_haversine() {
        let tiananmen = parse_lng_lat("116.397428, 39.90923").unwrap();
        let wangjing = parse_lng_lat("116.470527, 39.995817").unwrap();
        let dist = haversine_km(tiananmen, wangjing);
        assert!(dist > 10.0 && dist < 13.0, "unexpected distance: {dist}");
        assert!(parse_lng_lat("北京市朝阳区").is_none());
    }
}
