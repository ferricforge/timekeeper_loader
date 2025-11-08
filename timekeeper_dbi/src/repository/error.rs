use thiserror::Error;

/// Database abstraction layer errors
#[derive(Error, Debug)]
pub enum DatabaseError {
    #[error("Connection failed: {message}")]
    ConnectionFailed { message: String },

    #[error("Migration failed: {message}")]
    MigrationFailed { message: String },

    #[error("Query execution failed: {message}")]
    QueryFailed { message: String },

    #[error("Transaction failed: {message}")]
    TransactionFailed { message: String },

    #[error("Data conversion failed: {message}")]
    ConversionFailed { message: String },

    #[error("Configuration error: {message}")]
    ConfigurationError { message: String },

    #[error("Record not found: {entity_type} with identifier {identifier}")]
    NotFound { entity_type: String, identifier: String },

    #[error("Duplicate record: {entity_type} with identifier {identifier}")]
    DuplicateRecord { entity_type: String, identifier: String },

    #[error("Validation error: {message}")]
    ValidationError { message: String },

    #[error("Database error: {0}")]
    Other(#[from] anyhow::Error),
}

impl DatabaseError {
    /// Create a connection failed error
    pub fn connection_failed<T: Into<String>>(message: T) -> Self {
        Self::ConnectionFailed { message: message.into() }
    }

    /// Create a migration failed error
    pub fn migration_failed<T: Into<String>>(message: T) -> Self {
        Self::MigrationFailed { message: message.into() }
    }

    /// Create a query failed error
    pub fn query_failed<T: Into<String>>(message: T) -> Self {
        Self::QueryFailed { message: message.into() }
    }

    /// Create a transaction failed error
    pub fn transaction_failed<T: Into<String>>(message: T) -> Self {
        Self::TransactionFailed { message: message.into() }
    }

    /// Create a conversion failed error
    pub fn conversion_failed<T: Into<String>>(message: T) -> Self {
        Self::ConversionFailed { message: message.into() }
    }

    /// Create a configuration error
    pub fn configuration_error<T: Into<String>>(message: T) -> Self {
        Self::ConfigurationError { message: message.into() }
    }

    /// Create a not found error
    pub fn not_found<T: Into<String>, U: Into<String>>(
        entity_type: T,
        identifier: U,
    ) -> Self {
        Self::NotFound { entity_type: entity_type.into(), identifier: identifier.into() }
    }

    /// Create a duplicate record error
    pub fn duplicate_record<T: Into<String>, U: Into<String>>(
        entity_type: T,
        identifier: U,
    ) -> Self {
        Self::DuplicateRecord {
            entity_type: entity_type.into(),
            identifier: identifier.into(),
        }
    }

    /// Create a validation error
    pub fn validation_error<T: Into<String>>(message: T) -> Self {
        Self::ValidationError { message: message.into() }
    }

    pub fn validation_failed(message: String) -> Self {
        // Implement based on your error structure
        Self::ValidationError { message }
    }
}

#[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
impl From<sqlx::Error> for DatabaseError {
    fn from(err: sqlx::Error) -> Self {
        match err {
            sqlx::Error::RowNotFound => DatabaseError::NotFound {
                entity_type: "Record".to_string(),
                identifier: "unknown".to_string(),
            },
            sqlx::Error::Database(db_err) => {
                let message = db_err.message().to_string();
                if message.contains("UNIQUE constraint failed")
                    || message.contains("Duplicate entry")
                {
                    DatabaseError::DuplicateRecord {
                        entity_type: "Record".to_string(),
                        identifier: "unknown".to_string(),
                    }
                } else {
                    DatabaseError::QueryFailed { message }
                }
            }
            _ => DatabaseError::QueryFailed { message: err.to_string() },
        }
    }
}

/// Result type alias for database operations
pub type DatabaseResult<T> = Result<T, DatabaseError>;
