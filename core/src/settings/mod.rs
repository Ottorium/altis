//! Everything the user can set. Stored as one JSON document, so every field added later needs a
//! default: the settings of an install that predates it have to keep loading.

mod export;
mod favorites;
mod general;
mod notifications;
mod visual;

pub use export::SettingsExport;
pub use favorites::Favorites;
pub use general::{GeneralSettings, Tab, TimetableView};
pub use notifications::*;
pub use visual::*;

use serde::{Deserialize, Serialize};

#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub untis_auth: AuthSettings,
    pub b2e_auth: AuthSettings,
    pub visual_settings: VisualSettings,
    #[serde(default)]
    pub notification_settings: NotificationSettings,
    #[serde(default)]
    pub favorites: Favorites,
    #[serde(default)]
    pub general: GeneralSettings,
}

/// A login: for Untis the school, the user and the secret Untis hands out for other apps, for
/// the canteen its id, the mail address and the password
#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct AuthSettings {
    pub school_identifier: String,
    pub user_identifier: String,
    pub secret: String,
}

impl AuthSettings {
    pub fn is_complete(&self) -> bool {
        !self.school_identifier.is_empty() && !self.user_identifier.is_empty() && !self.secret.is_empty()
    }

    /// The login in the QR code Untis shows for its mobile app, under Profile → Data access:
    /// `untis://setschool?url=…&school=…&user=…&key=…&schoolNumber=…`
    pub fn from_untis_qr(text: &str) -> Result<Self, String> {
        let query = text.trim().strip_prefix("untis://setschool?").ok_or("Not an Untis Mobile QR code")?;
        let field = |name: &str| {
            query.split('&').filter_map(|pair| pair.split_once('=')).find(|(key, _)| *key == name).map(|(_, value)| percent_decode(value)).filter(|value| !value.is_empty())
        };
        let missing = |name: &str| format!("The QR code has no {name}");
        Ok(Self {
            school_identifier: field("school").ok_or_else(|| missing("school"))?,
            user_identifier: field("user").ok_or_else(|| missing("user"))?,
            secret: field("key").ok_or_else(|| missing("key"))?,
        })
    }
}

/// Undoes the `%XX` and `+` escapes of a URL's query
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes.get(index + 1..index + 3).and_then(|hex| std::str::from_utf8(hex).ok()).and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (bytes[index], hex) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                index += 3;
            }
            (b'+', _) => {
                decoded.push(b' ');
                index += 1;
            }
            (byte, _) => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_login_of_an_untis_mobile_qr_code() {
        let auth = AuthSettings::from_untis_qr("untis://setschool?url=school.webuntis.com&school=my%2Dschool&user=max&key=JBSWY3DPEHPK3PXP&schoolNumber=1234").unwrap();
        assert_eq!(auth, AuthSettings { school_identifier: "my-school".to_string(), user_identifier: "max".to_string(), secret: "JBSWY3DPEHPK3PXP".to_string() });
    }

    #[test]
    fn refuses_other_qr_codes() {
        assert!(AuthSettings::from_untis_qr("https://example.com").is_err());
        assert!(AuthSettings::from_untis_qr("untis://setschool?school=s&user=u").is_err());
    }
}
