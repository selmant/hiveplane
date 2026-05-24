use std::{fmt, io, str::FromStr};

use serde::{Deserialize, Serialize};
use sqlx::{
    Decode, Postgres, Type,
    error::BoxDynError,
    postgres::{PgTypeInfo, PgValueRef},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "PascalCase")]
pub enum ManagedResourceKind {
    Agent,
    AgentTask,
}

impl ManagedResourceKind {
    pub const ALL: [Self; 2] = [Self::Agent, Self::AgentTask];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::AgentTask => "AgentTask",
        }
    }
}

impl fmt::Display for ManagedResourceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ManagedResourceKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Agent" => Ok(Self::Agent),
            "AgentTask" => Ok(Self::AgentTask),
            _ => Err(format!(
                "unsupported managed resource kind `{value}`; supported kinds: Agent, AgentTask"
            )),
        }
    }
}

impl Type<Postgres> for ManagedResourceKind {
    fn type_info() -> PgTypeInfo {
        <String as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <String as Type<Postgres>>::compatible(ty)
    }
}

impl<'r> Decode<'r, Postgres> for ManagedResourceKind {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        let raw = <String as Decode<Postgres>>::decode(value)?;
        ManagedResourceKind::from_str(&raw).map_err(invalid_data_error)
    }
}

fn invalid_data_error(message: String) -> BoxDynError {
    Box::new(io::Error::new(io::ErrorKind::InvalidData, message))
}
