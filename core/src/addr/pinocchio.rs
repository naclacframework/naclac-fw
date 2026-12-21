//! The pinocchio runtime's `Address`: a transparent 32-byte array with the conversions and
//! trait impls the rest of naclac expects of an address.

use ::pinocchio::Address as PinocchioAddress;

#[cfg_attr(feature = "wincode", derive(wincode::SchemaWrite, wincode::SchemaRead))]
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(transparent)]
pub struct Address(pub [u8; 32]);

impl From<PinocchioAddress> for Address {
    #[inline(always)]
    fn from(address: PinocchioAddress) -> Self {
        // SAFETY: both types are a transparent `[u8; 32]`.
        unsafe { core::mem::transmute(address) }
    }
}

#[cfg(feature = "idl-build")]
impl naclac_idl::idl_type::NaclacIdlType for Address {
    fn idl_type() -> naclac_idl::idl_type::IdlJson {
        naclac_idl::idl_type::public_key()
    }

    fn idl_value(&self) -> alloc::string::String {
        crate::base58::encode_address_to_string(&self.0)
    }
}

#[cfg(feature = "bytemuck")]
unsafe impl bytemuck::Zeroable for Address {}
#[cfg(feature = "bytemuck")]
unsafe impl bytemuck::Pod for Address {}
#[cfg(feature = "bytemuck")]
unsafe impl bytemuck::ZeroableInOption for Address {}
#[cfg(feature = "bytemuck")]
unsafe impl bytemuck::PodInOption for Address {}
const _: () = assert!(core::mem::align_of::<Address>() == 1);
// SAFETY: asserted just above.
#[cfg(feature = "bytemuck")]
unsafe impl naclac_pod::Unaligned for Address {}
#[cfg(feature = "bytemuck")]
impl naclac_pod::PodValidate for Address {
    const TRIVIAL: bool = true;

    fn validate_bytes(_: &[u8]) -> core::result::Result<(), naclac_pod::PodError> {
        Ok(())
    }
}
#[cfg(feature = "bytemuck")]
impl naclac_pod::ZcCodec for Address {
    const SIZE: usize = 32;

    fn encode(&self, out: &mut [u8]) {
        if let Some(target) = out.get_mut(..32) {
            target.copy_from_slice(&self.0);
        }
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        Some(Self(bytes.get(..32)?.try_into().ok()?))
    }
}

impl core::ops::Deref for Address {
    type Target = [u8; 32];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl core::fmt::Debug for Address {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Address(")?;
        for byte in self.0.iter() {
            write!(f, "{:02x}", byte)?;
        }
        write!(f, ")")
    }
}

impl Address {
    pub const fn new_from_array(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn to_bytes(&self) -> [u8; 32] {
        self.0
    }

    #[inline(always)]
    pub fn from_address(addr: &PinocchioAddress) -> Self {
        // SAFETY: both types are a transparent `[u8; 32]`.
        Self(unsafe { *(addr as *const PinocchioAddress as *const [u8; 32]) })
    }

    #[inline(always)]
    pub fn from_address_ref(addr: &PinocchioAddress) -> &Self {
        // SAFETY: both types are `#[repr(transparent)]` over `[u8; 32]` (align 1).
        unsafe { &*(addr as *const PinocchioAddress as *const Self) }
    }

    #[inline(always)]
    pub fn as_address(&self) -> &PinocchioAddress {
        // SAFETY: both types are a transparent `[u8; 32]`.
        unsafe { &*(self.0.as_ptr() as *const PinocchioAddress) }
    }
}

impl AsRef<[u8]> for Address {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}
