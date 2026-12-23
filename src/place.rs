use serde::Serialize;

/// Where a visitor is, when you know better than their address says, as
/// behind Cloudflare (its `CF-IPCountry` and `CF-IPCity` headers).
///
/// ```
/// use mettr::{Event, Place};
///
/// let event = Event::new("signup").place(Place::new("UA").city("Kyiv"));
/// ```
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Place {
    country: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    region: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    region_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    city: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lat: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lon: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    timezone: Option<String>,
}

impl Place {
    /// A place by its country: ISO 3166-1's two letters, in capitals.
    pub fn new(country: impl Into<String>) -> Self {
        Self {
            country: country.into(),
            region: None,
            region_code: None,
            city: None,
            lat: None,
            lon: None,
            timezone: None,
        }
    }

    /// The region's name, up to 100 characters.
    #[must_use]
    pub fn region(mut self, region: impl Into<String>) -> Self {
        self.region = Some(region.into());
        self
    }

    /// The region's ISO 3166-2 code, with the country's or without
    /// (`"US-TX"`, `"TX"`).
    #[must_use]
    pub fn region_code(mut self, code: impl Into<String>) -> Self {
        self.region_code = Some(code.into());
        self
    }

    /// The city's name, up to 100 characters.
    #[must_use]
    pub fn city(mut self, city: impl Into<String>) -> Self {
        self.city = Some(city.into());
        self
    }

    /// Its latitude and longitude, in degrees.
    #[must_use]
    pub fn at(mut self, lat: f64, lon: f64) -> Self {
        self.lat = Some(lat);
        self.lon = Some(lon);
        self
    }

    /// Its time zone's name (`"Europe/Kyiv"`).
    #[must_use]
    pub fn timezone(mut self, timezone: impl Into<String>) -> Self {
        self.timezone = Some(timezone.into());
        self
    }
}
