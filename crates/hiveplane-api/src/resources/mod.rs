pub mod sync;
pub mod types;
pub mod validation;

pub use sync::{
    DesiredResourceDelta, DesiredStateSyncResponse, SyncReportRequest, SyncReportStatus,
};
pub use types::{
    DesiredResource, DesiredResourceCollectionResponse, DesiredResourceInput,
    DesiredResourceResponse, DesiredResourceSyncState, ManagedResourceIdentity,
    ManagedResourceKind, ManagedResourceSpec,
};
pub use validation::{
    ResourceValidationContext, ResourceValidationError, ValidatedDesiredResource,
    validate_desired_resource,
};
