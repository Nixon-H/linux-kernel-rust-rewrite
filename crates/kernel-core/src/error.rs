//! Strongly typed kernel-style error values.

/// Result type used by foundational kernel abstractions.
pub type KernelResult<T> = Result<T, KernelError>;

/// Portable kernel error categories with Linux-compatible errno numbers.
///
/// `errno()` returns the negative value conventionally stored in kernel integer return paths.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[repr(i32)]
pub enum KernelError {
    /// Operation is not permitted.
    OperationNotPermitted = 1,
    /// Requested object does not exist.
    NotFound = 2,
    /// Operation was interrupted.
    Interrupted = 4,
    /// Input or output error.
    Io = 5,
    /// Argument is invalid for the object or operation.
    InvalidArgument = 22,
    /// Insufficient memory is available.
    OutOfMemory = 12,
    /// Permission is denied for the requested access.
    PermissionDenied = 13,
    /// Object or resource already exists.
    AlreadyExists = 17,
    /// Resource is temporarily unavailable.
    Again = 11,
    /// Resource is busy.
    Busy = 16,
    /// Operation is not supported.
    NotSupported = 95,
    /// Operation would overflow the destination representation.
    Overflow = 75,
    /// State is not recoverable after a synchronization failure.
    StateNotRecoverable = 131,
}

impl KernelError {
    /// Return the negative errno value used by Linux kernel integer-return conventions.
    pub const fn errno(self) -> i32 {
        -(self as i32)
    }

    /// Return the positive portable errno number.
    pub const fn errno_number(self) -> i32 {
        self as i32
    }
}

impl core::fmt::Display for KernelError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let name = match self {
            Self::OperationNotPermitted => "operation not permitted",
            Self::NotFound => "not found",
            Self::Interrupted => "interrupted",
            Self::Io => "I/O error",
            Self::InvalidArgument => "invalid argument",
            Self::OutOfMemory => "out of memory",
            Self::PermissionDenied => "permission denied",
            Self::AlreadyExists => "already exists",
            Self::Again => "resource temporarily unavailable",
            Self::Busy => "resource busy",
            Self::NotSupported => "operation not supported",
            Self::Overflow => "value too large for defined data type",
            Self::StateNotRecoverable => "state not recoverable",
        };
        f.write_str(name)
    }
}

#[cfg(test)]
mod tests {
    use super::KernelError;

    #[test]
    fn errno_uses_linux_negative_return_convention() {
        assert_eq!(KernelError::InvalidArgument.errno(), -22);
        assert_eq!(KernelError::InvalidArgument.errno_number(), 22);
    }
}
