// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Input validation for prompt values.
//!
//! [`Validate<T>`] is implemented by sync closures, async closures, or
//! Standard Schema adapters. In Rust:
//!
//! - [`SyncValidate`] wraps sync closures, [`AsyncValidate`] wraps async
//!   ones (blanket impls over `Fn` are not possible without specialization).
//! - [`StandardValidate`] adapts any [`StandardSchema`] implementation.
//!
//! Validators receive the value **by value** (`Option<T>`, cloned by the
//! prompt) and return a `'static` boxed future, which lets the prompt drop
//! all borrows while awaiting — keypresses during async validation are
//! ignored.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

/// The normalized result of running a validator.
///
/// `Valid` accepts the input, `Invalid` shows the message as the
/// validation error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationOutcome {
    Valid,
    Invalid(String),
}

impl ValidationOutcome {
    pub fn from_option(message: Option<String>) -> Self {
        match message {
            Some(msg) => ValidationOutcome::Invalid(msg),
            None => ValidationOutcome::Valid,
        }
    }
}

/// A boxed validation future (`'static`; the value is owned).
pub type ValidateFuture = Pin<Box<dyn Future<Output = Result<ValidationOutcome, String>>>>;

/// A validator for prompt input.
///
/// `Err(String)` models a thrown error: the string is used as the
/// validation message (empty becomes `'Validation failed'`).
pub trait Validate<T>: Send + Sync {
    fn validate(&self, value: Option<T>) -> ValidateFuture;
}

/// Whether a validator resolves asynchronously — used to decide whether the
/// prompt enters the `'validating'` state.
pub trait MaybeAsync {
    fn is_async(&self) -> bool;
}

/// A synchronous validator wrapper.
pub struct SyncValidate<F>(pub F);

/// An asynchronous validator wrapper.
pub struct AsyncValidate<F>(pub F);

/// Conversion into a [`ValidationOutcome`], for validator return types.
pub trait IntoValidation {
    fn into_validation(self) -> Result<ValidationOutcome, String>;
}

impl IntoValidation for Option<String> {
    fn into_validation(self) -> Result<ValidationOutcome, String> {
        Ok(ValidationOutcome::from_option(self))
    }
}

impl IntoValidation for String {
    fn into_validation(self) -> Result<ValidationOutcome, String> {
        Ok(ValidationOutcome::Invalid(self))
    }
}

impl<E: ToString> IntoValidation for Result<Option<String>, E> {
    fn into_validation(self) -> Result<ValidationOutcome, String> {
        self.map(ValidationOutcome::from_option)
            .map_err(|e| e.to_string())
    }
}

impl IntoValidation for Result<ValidationOutcome, String> {
    fn into_validation(self) -> Result<ValidationOutcome, String> {
        self
    }
}

impl IntoValidation for ValidationOutcome {
    fn into_validation(self) -> Result<ValidationOutcome, String> {
        Ok(self)
    }
}

impl<T, F, R> Validate<T> for SyncValidate<F>
where
    T: Send + 'static,
    F: Fn(Option<T>) -> R + Send + Sync,
    R: IntoValidation,
{
    fn validate(&self, value: Option<T>) -> ValidateFuture {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (self.0)(value).into_validation()
        }));
        Box::pin(async move {
            match result {
                Ok(r) => r,
                Err(payload) => Err(panic_message(payload)),
            }
        })
    }
}

impl<T, F, Fut, R> Validate<T> for AsyncValidate<F>
where
    T: Send + 'static,
    F: Fn(Option<T>) -> Fut + Send + Sync,
    Fut: Future<Output = R> + 'static,
    R: IntoValidation,
{
    fn validate(&self, value: Option<T>) -> ValidateFuture {
        let fut = (self.0)(value);
        Box::pin(async move { fut.await.into_validation() })
    }
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "Validation failed".to_string()
    }
}

/// Type-erased validator stored in prompt options.
pub type SharedValidate<T> = Arc<dyn Validate<T> + Send + Sync>;

/// Build a [`SharedValidate`] from a sync closure.
///
/// ```
/// # use termask::validation::sync_validate;
/// let v = sync_validate(|value: Option<String>| {
///     if value.as_deref() == Some("ok") { None } else { Some("bad".to_string()) }
/// });
/// ```
pub fn sync_validate<T, F, R>(f: F) -> SharedValidate<T>
where
    T: Send + 'static,
    F: Fn(Option<T>) -> R + Send + Sync + 'static,
    R: IntoValidation,
{
    Arc::new(SyncValidate(f))
}

/// Build a [`SharedValidate`] from an async closure.
///
/// ```
/// use futures::executor::block_on;
/// use termask::validation::{async_validate, run_validation, ValidationOutcome};
///
/// let validate = async_validate(|value: Option<String>| async move {
///     if value.as_deref() == Some("ok") {
///         None
///     } else {
///         Some("expected ok".to_string())
///     }
/// });
///
/// let result = block_on(run_validation(&*validate, Some("ok".to_string())));
/// assert_eq!(result, Ok(ValidationOutcome::Valid));
/// ```
pub fn async_validate<T, F, Fut, R>(f: F) -> SharedValidate<T>
where
    T: Send + 'static,
    F: Fn(Option<T>) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = R> + 'static,
    R: IntoValidation,
{
    Arc::new(AsyncValidate(f))
}

// ---------------------------------------------------------------------------
// Standard Schema (https://standardschema.dev/schema) types plus a
// validator adapter.
// ---------------------------------------------------------------------------

/// A single validation issue (`StandardSchemaV1.Issue`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub message: String,
}

/// The result of a Standard Schema validation.
#[derive(Debug)]
pub enum SchemaResult<T> {
    Success { value: T },
    Failure { issues: Vec<Issue> },
}

impl<T> SchemaResult<T> {
    /// First issue message, like `result.issues?.at(0)?.message`.
    pub fn first_issue_message(&self) -> Option<String> {
        match self {
            SchemaResult::Failure { issues } => issues.first().map(|i| i.message.clone()),
            SchemaResult::Success { .. } => None,
        }
    }
}

/// A Standard Schema validator (`StandardSchemaV1`).
pub trait StandardSchema<T>: Send + Sync {
    fn validate_schema(
        &self,
        value: Option<T>,
    ) -> Pin<Box<dyn Future<Output = Result<SchemaResult<T>, String>>>>;
}

/// Adapter implementing [`Validate`] for any [`StandardSchema`].
///
/// The schema may validate synchronously or asynchronously; the prompt
/// detects which via a first poll.
pub struct StandardValidate<S, T>(pub S, pub std::marker::PhantomData<fn() -> T>);

impl<S, T> Validate<T> for StandardValidate<S, T>
where
    S: StandardSchema<T>,
    T: Send + 'static,
{
    fn validate(&self, value: Option<T>) -> ValidateFuture {
        let fut = self.0.validate_schema(value);
        Box::pin(async move {
            match fut.await {
                Ok(result) => Ok(ValidationOutcome::from_option(result.first_issue_message())),
                Err(e) => Err(e),
            }
        })
    }
}

/// Run a validator. The returned future resolves to
/// `Ok(ValidationOutcome)` on a handled problem or `Err(message)` on a
/// thrown/rejected error.
pub fn run_validation<T>(validate: &dyn Validate<T>, value: Option<T>) -> ValidateFuture {
    validate.validate(value)
}
