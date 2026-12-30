use thiserror::Error;

#[derive(Error, Debug)]
pub enum ClientError {
    #[error("Application failure: {0}")]
    ApplicationError(String),

    #[error("Mapping failure: {0}")]
    MappingError(String),

    #[error("Missing element: {0}")]
    MissingElementError(String),

    #[error("Generic failure: {0}")]
    GenericError(String),

    #[error("Connection IO failure: {0}")]
    ConnectionIoError(#[from] std::io::Error),

    #[error("Connection request failure: {0}")]
    ConnectionRequestError(String),

    #[error("Tide framework error: {0}")]
    TideError(String),

    #[error("PKCS8 error: {0}")]
    Pkcs8Error(String),

    #[error("Signature error: {0}")]
    SignatureError(String),

    #[error("XML deserialisation error: {0}")]
    XmlDeError(String),

    #[error("Serialisation error: {0}")]
    SerdeError(String),

    #[error("Time parse error: {0}")]
    TimeParseError(#[from] chrono::ParseError),

    #[error("JSON error: {0}")]
    JsonError(#[from] serde_json::Error),
}

impl From<tide::Error> for ClientError {
    fn from(error: tide::Error) -> Self {
        ClientError::TideError(error.to_string())
    }
}

impl From<Box<dyn serde::ser::StdError>> for ClientError {
    fn from(error: Box<dyn serde::ser::StdError>) -> Self {
        ClientError::SerdeError(error.to_string())
    }
}
