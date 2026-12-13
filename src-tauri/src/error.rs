use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Kasa kilitli")]
    Locked,
    #[error("Ana şifre yanlış")]
    WrongPassword,
    #[error("Kasa zaten var")]
    VaultExists,
    #[error("Kasa dosyası bozuk: {0}")]
    Corrupt(String),
    #[error("Şifreleme hatası: {0}")]
    Crypto(String),
    #[error("Bulunamadı: {0}")]
    NotFound(String),
    #[error("Dosya hatası: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
