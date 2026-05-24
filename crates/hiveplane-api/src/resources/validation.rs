use std::collections::BTreeSet;

use hiveplane_core::types::{agent::AgentSpec, task::AgentTaskSpec};

use crate::error::{ApiError, ValidationErrorDetail};
use crate::resources::types::{
    DesiredResource, DesiredResourceInput, ManagedResourceIdentity, ManagedResourceKind,
    ManagedResourceSpec,
};

#[derive(Debug, Clone, Default)]
pub struct ResourceValidationContext {
    active_resources: BTreeSet<(ManagedResourceKind, String, String)>,
}

impl ResourceValidationContext {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_resources<'a>(resources: impl IntoIterator<Item = &'a DesiredResource>) -> Self {
        let mut active_resources = BTreeSet::new();

        for resource in resources {
            if resource.is_deleted() {
                continue;
            }

            active_resources.insert((
                resource.identity.kind,
                resource.identity.namespace.clone(),
                resource.identity.name.clone(),
            ));
        }

        Self { active_resources }
    }

    pub fn insert(&mut self, identity: ManagedResourceIdentity) {
        self.active_resources
            .insert((identity.kind, identity.namespace, identity.name));
    }

    pub fn contains(&self, kind: ManagedResourceKind, namespace: &str, name: &str) -> bool {
        self.active_resources
            .contains(&(kind, namespace.to_string(), name.to_string()))
    }
}

#[derive(Debug, Clone)]
pub struct ValidatedDesiredResource {
    pub identity: ManagedResourceIdentity,
    pub spec: ManagedResourceSpec,
}

impl ValidatedDesiredResource {
    pub fn canonical_spec(&self) -> Result<serde_json::Value, serde_json::Error> {
        self.spec.clone().into_json()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceValidationError {
    pub error: String,
    pub validation_errors: Vec<ValidationErrorDetail>,
}

impl ResourceValidationError {
    fn new(error: impl Into<String>) -> Self {
        Self {
            error: error.into(),
            validation_errors: Vec::new(),
        }
    }

    fn push(&mut self, field: impl Into<String>, message: impl Into<String>) {
        self.validation_errors
            .push(ValidationErrorDetail::new(field, message));
    }

    fn into_result<T>(self, value: T) -> Result<T, Self> {
        if self.validation_errors.is_empty() {
            Ok(value)
        } else {
            Err(self)
        }
    }
}

impl From<ResourceValidationError> for ApiError {
    fn from(value: ResourceValidationError) -> Self {
        ApiError::validation(value.error, value.validation_errors)
    }
}

pub fn validate_desired_resource(
    input: DesiredResourceInput,
    context: &ResourceValidationContext,
) -> Result<ValidatedDesiredResource, ResourceValidationError> {
    let DesiredResourceInput {
        identity,
        spec,
        annotations: _,
    } = input;
    let mut errors = ResourceValidationError::new(format!("invalid {} spec", identity.kind));

    if identity.namespace.trim().is_empty() {
        errors.push("namespace", "namespace must not be empty");
    }
    if identity.name.trim().is_empty() {
        errors.push("name", "name must not be empty");
    }

    let spec = match identity.kind {
        ManagedResourceKind::Agent => deserialize_spec::<AgentSpec>(identity.kind, spec)?,
        ManagedResourceKind::AgentTask => deserialize_spec::<AgentTaskSpec>(identity.kind, spec)?,
    };

    match &spec {
        ManagedResourceSpec::Agent(spec) => {
            validate_agent_spec(spec, &identity.namespace, errors.validation_errors.as_mut())
        }
        ManagedResourceSpec::AgentTask(spec) => validate_task_spec(
            spec,
            &identity.namespace,
            context,
            errors.validation_errors.as_mut(),
        ),
    }

    errors.into_result(ValidatedDesiredResource { identity, spec })
}

fn deserialize_spec<T>(
    kind: ManagedResourceKind,
    spec: serde_json::Value,
) -> Result<ManagedResourceSpec, ResourceValidationError>
where
    T: serde::de::DeserializeOwned + IntoManagedResourceSpec,
{
    serde_json::from_value::<T>(spec)
        .map(IntoManagedResourceSpec::into_managed_resource_spec)
        .map_err(|error| ResourceValidationError {
            error: format!("invalid {} spec", kind),
            validation_errors: vec![ValidationErrorDetail::new("spec", error.to_string())],
        })
}

trait IntoManagedResourceSpec {
    fn into_managed_resource_spec(self) -> ManagedResourceSpec;
}

impl IntoManagedResourceSpec for AgentSpec {
    fn into_managed_resource_spec(self) -> ManagedResourceSpec {
        ManagedResourceSpec::Agent(self)
    }
}

impl IntoManagedResourceSpec for AgentTaskSpec {
    fn into_managed_resource_spec(self) -> ManagedResourceSpec {
        ManagedResourceSpec::AgentTask(self)
    }
}

fn validate_agent_spec(
    spec: &AgentSpec,
    namespace: &str,
    validation_errors: &mut Vec<ValidationErrorDetail>,
) {
    if spec.template.image.trim().is_empty() {
        validation_errors.push(ValidationErrorDetail::new(
            "spec.template.image",
            "agent image must be specified",
        ));
    }

    if let Some(model) = &spec.template.model
        && model.name.trim().is_empty()
    {
        validation_errors.push(ValidationErrorDetail::new(
            "spec.template.model.name",
            "model name must not be empty",
        ));
    }

    if let Some(history) = &spec.history_config
        && history.recovery_mode.is_some()
        && history.backend.is_none()
    {
        validation_errors.push(ValidationErrorDetail::new(
            "spec.historyConfig.backend",
            format!("recovery mode requires a history backend in namespace `{namespace}`"),
        ));
    }

    if let Some(models) = &spec
        .budget
        .as_ref()
        .and_then(|budget| budget.allowed_models.as_ref())
    {
        for (index, model) in models.iter().enumerate() {
            if model.trim().is_empty() {
                validation_errors.push(ValidationErrorDetail::new(
                    format!("spec.budget.allowedModels[{index}]"),
                    "allowed model must not be empty",
                ));
            }
        }
    }
}

fn validate_task_spec(
    spec: &AgentTaskSpec,
    namespace: &str,
    context: &ResourceValidationContext,
    validation_errors: &mut Vec<ValidationErrorDetail>,
) {
    if spec.agent_ref.trim().is_empty() {
        validation_errors.push(ValidationErrorDetail::new(
            "spec.agentRef",
            "agent reference must not be empty",
        ));
    } else if !context.contains(ManagedResourceKind::Agent, namespace, &spec.agent_ref) {
        validation_errors.push(ValidationErrorDetail::new(
            "spec.agentRef",
            format!(
                "referenced Agent `{}` was not found in namespace `{namespace}`",
                spec.agent_ref
            ),
        ));
    }

    if spec.input.prompt.trim().is_empty() {
        validation_errors.push(ValidationErrorDetail::new(
            "spec.input.prompt",
            "task prompt must not be empty",
        ));
    }
}
