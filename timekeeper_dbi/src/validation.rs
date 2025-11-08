use rust_decimal::Decimal;
use sqlx::Error as SqlxError;
use tracing::error;

#[derive(Debug, thiserror::Error)]
pub enum ValidationError {
    #[error("Invalid decimal conversion: {0}")]
    InvalidDecimal(#[from] rust_decimal::Error),
    #[error("Database error: {0}")]
    Database(#[from] SqlxError),
    #[error("Validation error: {message}")]
    Validation { message: String },
}

/// Validates that a string is not empty
pub fn validate_not_empty(
    value: &str,
    field_name: &str,
    context: &str,
) -> Result<(), ValidationError> {
    if value.trim().is_empty() {
        let error_msg = format!("{} cannot be empty", field_name);
        error!(context = context, field = field_name, "{}", error_msg);
        return Err(ValidationError::Validation { message: error_msg });
    }
    Ok(())
}

/// Validates that a decimal is non-negative
pub fn validate_non_negative_decimal(
    value: Decimal,
    field_name: &str,
    context: &str,
) -> Result<(), ValidationError> {
    if value < Decimal::ZERO {
        let error_msg = format!("{} cannot be negative", field_name);
        error!(context = context, field = field_name, value = %value, "{}", error_msg);
        return Err(ValidationError::Validation { message: error_msg });
    }
    Ok(())
}

/// Validates that an i64 is non-negative
pub fn validate_non_negative_i64(
    value: i64,
    field_name: &str,
    context: &str,
) -> Result<(), ValidationError> {
    if value < 0 {
        let error_msg = format!("{} cannot be negative", field_name);
        error!(context = context, field = field_name, value = value, "{}", error_msg);
        return Err(ValidationError::Validation { message: error_msg });
    }
    Ok(())
}

/// Safely converts a Decimal to f64 with error logging
pub fn decimal_to_f64(
    value: Decimal,
    field_name: &str,
    context: &str,
) -> Result<f64, ValidationError> {
    value.try_into().map_err(|e| {
        error!(
            context = context,
            field = field_name,
            value = %value,
            "Failed to convert decimal to f64: {}",
            e
        );
        ValidationError::InvalidDecimal(e)
    })
}

/// Converts ValidationError to SqlxError for use in DbObject trait
pub fn validation_to_sqlx_error(e: ValidationError) -> SqlxError {
    SqlxError::Protocol(format!("{}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    const FLOAT_PRECISION: f64 = 1e-10;

    // validate_not_empty tests
    #[test]
    fn validate_not_empty_accepts_valid_string() {
        let result = validate_not_empty("valid string", "field", "context");
        assert!(result.is_ok());
    }

    #[test]
    fn validate_not_empty_rejects_empty_string() {
        let result = validate_not_empty("", "field", "context");
        assert!(matches!(result, Err(ValidationError::Validation { .. })));
    }

    #[test]
    fn validate_not_empty_rejects_whitespace_only() {
        let result = validate_not_empty("   ", "field", "context");
        assert!(matches!(result, Err(ValidationError::Validation { .. })));
    }

    // validate_non_negative_decimal tests
    #[test]
    fn validate_non_negative_decimal_accepts_positive() {
        let value = Decimal::from_str("123.45").unwrap();
        let result = validate_non_negative_decimal(value, "field", "context");
        assert!(result.is_ok());
    }

    #[test]
    fn validate_non_negative_decimal_accepts_zero() {
        let result = validate_non_negative_decimal(Decimal::ZERO, "field", "context");
        assert!(result.is_ok());
    }

    #[test]
    fn validate_non_negative_decimal_rejects_negative() {
        let value = Decimal::from_str("-123.45").unwrap();
        let result = validate_non_negative_decimal(value, "field", "context");
        assert!(matches!(result, Err(ValidationError::Validation { .. })));
    }

    #[test]
    fn validate_non_negative_decimal_accepts_max() {
        let result = validate_non_negative_decimal(Decimal::MAX, "field", "context");
        assert!(result.is_ok());
    }

    // validate_non_negative_i64 tests
    #[test]
    fn validate_non_negative_i64_accepts_positive() {
        let result = validate_non_negative_i64(12345, "field", "context");
        assert!(result.is_ok());
    }

    #[test]
    fn validate_non_negative_i64_accepts_zero() {
        let result = validate_non_negative_i64(0, "field", "context");
        assert!(result.is_ok());
    }

    #[test]
    fn validate_non_negative_i64_rejects_negative() {
        let result = validate_non_negative_i64(-1, "field", "context");
        assert!(matches!(result, Err(ValidationError::Validation { .. })));
    }

    #[test]
    fn validate_non_negative_i64_accepts_max() {
        let result = validate_non_negative_i64(i64::MAX, "field", "context");
        assert!(result.is_ok());
    }

    // decimal_to_f64 tests
    #[test]
    fn decimal_to_f64_converts_positive() {
        let value = Decimal::from_str("123.45").unwrap();
        let result = decimal_to_f64(value, "field", "context").unwrap();
        assert!((result - 123.45).abs() < FLOAT_PRECISION);
    }

    #[test]
    fn decimal_to_f64_converts_zero() {
        let result = decimal_to_f64(Decimal::ZERO, "field", "context").unwrap();
        assert_eq!(result, 0.0);
    }

    #[test]
    fn decimal_to_f64_converts_negative() {
        let value = Decimal::from_str("-123.45").unwrap();
        let result = decimal_to_f64(value, "field", "context").unwrap();
        assert!((result - (-123.45)).abs() < FLOAT_PRECISION);
    }

    #[test]
    fn decimal_to_f64_converts_small_value() {
        let value = Decimal::from_str("0.00001").unwrap();
        let result = decimal_to_f64(value, "field", "context").unwrap();
        assert!((result - 0.00001).abs() < FLOAT_PRECISION);
    }

    #[test]
    fn decimal_to_f64_converts_large_value() {
        let value = Decimal::from_str("999999999.99").unwrap();
        let result = decimal_to_f64(value, "field", "context").unwrap();
        assert!((result - 999999999.99).abs() < 0.01);
    }

    // validation_to_sqlx_error test
    #[test]
    fn validation_to_sqlx_error_converts_validation_error() {
        let validation_error =
            ValidationError::Validation { message: "test error".to_string() };

        let sqlx_error = validation_to_sqlx_error(validation_error);

        assert!(matches!(sqlx_error, sqlx::Error::Protocol(_)));
    }
}
