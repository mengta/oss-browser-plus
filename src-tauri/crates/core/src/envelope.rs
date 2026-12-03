use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};

use crate::errors::AppError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailureTarget {
    pub path: String,
    pub name: String,
    #[serde(rename = "isFolder")]
    pub is_folder: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailureItem {
    pub item: FailureTarget,
    pub message: String,
}

impl FailureItem {
    pub fn new(
        path: impl Into<String>,
        name: impl Into<String>,
        is_folder: bool,
        message: impl Into<String>,
    ) -> Self {
        Self {
            item: FailureTarget {
                path: path.into(),
                name: name.into(),
                is_folder,
            },
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrEnvelope {
    ok: bool,
    pub code: String,
    pub message: String,
    #[serde(rename = "requestId", skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    #[serde(rename = "ecCode", skip_serializing_if = "Option::is_none")]
    pub ec_code: Option<String>,
    #[serde(rename = "hostId", skip_serializing_if = "Option::is_none")]
    pub host_id: Option<String>,
    #[serde(rename = "statusCode", skip_serializing_if = "Option::is_none")]
    pub status_code: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failures: Option<Vec<FailureItem>>,
}

impl ErrEnvelope {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            ok: false,
            code: code.into(),
            message: message.into(),
            request_id: None,
            ec_code: None,
            host_id: None,
            status_code: None,
            failures: None,
        }
    }

    pub fn from_error(error: &AppError) -> Self {
        Self::new(error.code(), error.message())
    }

    pub fn with_request_id(mut self, request_id: impl Into<String>) -> Self {
        self.request_id = Some(request_id.into());
        self
    }

    pub fn with_ec_code(mut self, ec_code: impl Into<String>) -> Self {
        self.ec_code = Some(ec_code.into());
        self
    }

    pub fn with_host_id(mut self, host_id: impl Into<String>) -> Self {
        self.host_id = Some(host_id.into());
        self
    }

    pub fn with_status_code(mut self, status_code: u16) -> Self {
        self.status_code = Some(status_code);
        self
    }

    pub fn with_failures(mut self, failures: Vec<FailureItem>) -> Self {
        self.failures = Some(failures);
        self
    }

    pub fn ok(&self) -> bool {
        self.ok
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Envelope<T> {
    Ok(T),
    Err(ErrEnvelope),
}

impl<T> Envelope<T> {
    pub fn ok(data: T) -> Self {
        Self::Ok(data)
    }

    pub fn err(error: ErrEnvelope) -> Self {
        Self::Err(error)
    }

    pub fn from_error(error: &AppError) -> Self {
        Self::Err(ErrEnvelope::from_error(error))
    }

    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Ok(_))
    }

    pub fn into_data(self) -> Option<T> {
        match self {
            Self::Ok(data) => Some(data),
            Self::Err(_) => None,
        }
    }
}

impl<T: Serialize> Serialize for Envelope<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Ok(data) => {
                let mut state = serializer.serialize_struct("Envelope", 2)?;
                state.serialize_field("ok", &true)?;
                state.serialize_field("data", data)?;
                state.end()
            }
            Self::Err(error) => error.serialize(serializer),
        }
    }
}
