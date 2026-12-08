use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Roles are fixed by the database CHECK constraint. Never free-form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Role {
    Admin,
    SecurityAdmin,
    LabAuditor,
    Weighbridge,
    CustomsBuyer,
    Operator,
}

impl Role {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ADMIN" => Some(Role::Admin),
            "SECURITY_ADMIN" => Some(Role::SecurityAdmin),
            "LAB_AUDITOR" => Some(Role::LabAuditor),
            "WEIGHBRIDGE" => Some(Role::Weighbridge),
            "CUSTOMS_BUYER" => Some(Role::CustomsBuyer),
            "OPERATOR" => Some(Role::Operator),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Admin => "ADMIN",
            Role::SecurityAdmin => "SECURITY_ADMIN",
            Role::LabAuditor => "LAB_AUDITOR",
            Role::Weighbridge => "WEIGHBRIDGE",
            Role::CustomsBuyer => "CUSTOMS_BUYER",
            Role::Operator => "OPERATOR",
        }
    }

    pub fn is_admin(self) -> bool {
        matches!(self, Role::Admin | Role::SecurityAdmin)
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Guard: the caller must hold one of the supplied roles.
pub fn require_roles(role: Role, allowed: &[Role]) -> Result<(), AppError> {
    if allowed.contains(&role) {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "RBAC_DENIED",
            format!("role {} is not permitted for this operation", role),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_roundtrip() {
        for role in [
            Role::Admin,
            Role::SecurityAdmin,
            Role::LabAuditor,
            Role::Weighbridge,
            Role::CustomsBuyer,
            Role::Operator,
        ] {
            assert_eq!(Role::parse(role.as_str()), Some(role));
        }
        assert_eq!(Role::parse("root"), None);
    }

    #[test]
    fn guards_work() {
        assert!(require_roles(Role::LabAuditor, &[Role::LabAuditor, Role::Admin]).is_ok());
        assert!(require_roles(Role::Operator, &[Role::LabAuditor, Role::Admin]).is_err());
    }
}
