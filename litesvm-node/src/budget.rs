//! The compute budget litesvm runs transactions under, as a plain object with
//! one BigInt per field of the Solana type. Converting back starts from the
//! default budget and replaces every field, so each value a caller passes is
//! range-checked and none is dropped.

use {
    crate::convert::{bigint_to_u32, bigint_to_u64, bigint_to_usize},
    napi::bindgen_prelude::{BigInt, Result},
    napi_derive::napi,
    solana_compute_budget::compute_budget::ComputeBudget as SolanaComputeBudget,
};

macro_rules! assign_fields {
    ($budget:ident, $config:ident; $($convert:ident: $field:ident => $name:literal,)*) => {
        $(
            $budget.$field = $convert(&$config.$field, concat!("computeBudget.", $name))?;
        )*
    };
}

#[napi(object)]
pub struct ComputeBudget {
    pub compute_unit_limit: BigInt,
    pub log_64_units: BigInt,
    pub create_program_address_units: BigInt,
    pub invoke_units: BigInt,
    pub max_instruction_stack_depth: BigInt,
    pub max_instruction_trace_length: BigInt,
    pub sha256_base_cost: BigInt,
    pub sha256_byte_cost: BigInt,
    pub sha256_max_slices: BigInt,
    pub max_call_depth: BigInt,
    pub stack_frame_size: BigInt,
    pub log_pubkey_units: BigInt,
    pub cpi_bytes_per_unit: BigInt,
    pub sysvar_base_cost: BigInt,
    pub secp256k1_recover_cost: BigInt,
    pub syscall_base_cost: BigInt,
    pub curve25519_edwards_validate_point_cost: BigInt,
    pub curve25519_edwards_add_cost: BigInt,
    pub curve25519_edwards_subtract_cost: BigInt,
    pub curve25519_edwards_multiply_cost: BigInt,
    pub curve25519_edwards_msm_base_cost: BigInt,
    pub curve25519_edwards_msm_incremental_cost: BigInt,
    pub curve25519_ristretto_validate_point_cost: BigInt,
    pub curve25519_ristretto_add_cost: BigInt,
    pub curve25519_ristretto_subtract_cost: BigInt,
    pub curve25519_ristretto_multiply_cost: BigInt,
    pub curve25519_ristretto_msm_base_cost: BigInt,
    pub curve25519_ristretto_msm_incremental_cost: BigInt,
    pub heap_size: BigInt,
    pub heap_cost: BigInt,
    pub mem_op_base_cost: BigInt,
    pub alt_bn128_g1_addition_cost: BigInt,
    pub alt_bn128_g2_addition_cost: BigInt,
    pub alt_bn128_g1_multiplication_cost: BigInt,
    pub alt_bn128_g2_multiplication_cost: BigInt,
    pub alt_bn128_pairing_one_pair_cost_first: BigInt,
    pub alt_bn128_pairing_one_pair_cost_other: BigInt,
    pub big_modular_exponentiation_base_cost: BigInt,
    pub big_modular_exponentiation_cost_divisor: BigInt,
    pub poseidon_cost_coefficient_a: BigInt,
    pub poseidon_cost_coefficient_c: BigInt,
    pub get_remaining_compute_units_cost: BigInt,
    pub alt_bn128_g1_compress: BigInt,
    pub alt_bn128_g1_decompress: BigInt,
    pub alt_bn128_g2_compress: BigInt,
    pub alt_bn128_g2_decompress: BigInt,
    pub bls12_381_g1_add_cost: BigInt,
    pub bls12_381_g2_add_cost: BigInt,
    pub bls12_381_g1_subtract_cost: BigInt,
    pub bls12_381_g2_subtract_cost: BigInt,
    pub bls12_381_g1_multiply_cost: BigInt,
    pub bls12_381_g2_multiply_cost: BigInt,
    pub bls12_381_g1_decompress_cost: BigInt,
    pub bls12_381_g2_decompress_cost: BigInt,
    pub bls12_381_g1_validate_cost: BigInt,
    pub bls12_381_g2_validate_cost: BigInt,
    pub bls12_381_one_pair_cost: BigInt,
    pub bls12_381_additional_pair_cost: BigInt,
}

fn usize_to_bigint(value: usize) -> BigInt {
    BigInt::from(value as u64)
}

impl ComputeBudget {
    pub(crate) fn from_solana(budget: &SolanaComputeBudget) -> Self {
        Self {
            compute_unit_limit: BigInt::from(budget.compute_unit_limit),
            log_64_units: BigInt::from(budget.log_64_units),
            create_program_address_units: BigInt::from(budget.create_program_address_units),
            invoke_units: BigInt::from(budget.invoke_units),
            max_instruction_stack_depth: usize_to_bigint(budget.max_instruction_stack_depth),
            max_instruction_trace_length: usize_to_bigint(budget.max_instruction_trace_length),
            sha256_base_cost: BigInt::from(budget.sha256_base_cost),
            sha256_byte_cost: BigInt::from(budget.sha256_byte_cost),
            sha256_max_slices: BigInt::from(budget.sha256_max_slices),
            max_call_depth: usize_to_bigint(budget.max_call_depth),
            stack_frame_size: usize_to_bigint(budget.stack_frame_size),
            log_pubkey_units: BigInt::from(budget.log_pubkey_units),
            cpi_bytes_per_unit: BigInt::from(budget.cpi_bytes_per_unit),
            sysvar_base_cost: BigInt::from(budget.sysvar_base_cost),
            secp256k1_recover_cost: BigInt::from(budget.secp256k1_recover_cost),
            syscall_base_cost: BigInt::from(budget.syscall_base_cost),
            curve25519_edwards_validate_point_cost: BigInt::from(
                budget.curve25519_edwards_validate_point_cost,
            ),
            curve25519_edwards_add_cost: BigInt::from(budget.curve25519_edwards_add_cost),
            curve25519_edwards_subtract_cost: BigInt::from(budget.curve25519_edwards_subtract_cost),
            curve25519_edwards_multiply_cost: BigInt::from(budget.curve25519_edwards_multiply_cost),
            curve25519_edwards_msm_base_cost: BigInt::from(budget.curve25519_edwards_msm_base_cost),
            curve25519_edwards_msm_incremental_cost: BigInt::from(
                budget.curve25519_edwards_msm_incremental_cost,
            ),
            curve25519_ristretto_validate_point_cost: BigInt::from(
                budget.curve25519_ristretto_validate_point_cost,
            ),
            curve25519_ristretto_add_cost: BigInt::from(budget.curve25519_ristretto_add_cost),
            curve25519_ristretto_subtract_cost: BigInt::from(
                budget.curve25519_ristretto_subtract_cost,
            ),
            curve25519_ristretto_multiply_cost: BigInt::from(
                budget.curve25519_ristretto_multiply_cost,
            ),
            curve25519_ristretto_msm_base_cost: BigInt::from(
                budget.curve25519_ristretto_msm_base_cost,
            ),
            curve25519_ristretto_msm_incremental_cost: BigInt::from(
                budget.curve25519_ristretto_msm_incremental_cost,
            ),
            heap_size: BigInt::from(u64::from(budget.heap_size)),
            heap_cost: BigInt::from(budget.heap_cost),
            mem_op_base_cost: BigInt::from(budget.mem_op_base_cost),
            alt_bn128_g1_addition_cost: BigInt::from(budget.alt_bn128_g1_addition_cost),
            alt_bn128_g2_addition_cost: BigInt::from(budget.alt_bn128_g2_addition_cost),
            alt_bn128_g1_multiplication_cost: BigInt::from(budget.alt_bn128_g1_multiplication_cost),
            alt_bn128_g2_multiplication_cost: BigInt::from(budget.alt_bn128_g2_multiplication_cost),
            alt_bn128_pairing_one_pair_cost_first: BigInt::from(
                budget.alt_bn128_pairing_one_pair_cost_first,
            ),
            alt_bn128_pairing_one_pair_cost_other: BigInt::from(
                budget.alt_bn128_pairing_one_pair_cost_other,
            ),
            big_modular_exponentiation_base_cost: BigInt::from(
                budget.big_modular_exponentiation_base_cost,
            ),
            big_modular_exponentiation_cost_divisor: BigInt::from(
                budget.big_modular_exponentiation_cost_divisor,
            ),
            poseidon_cost_coefficient_a: BigInt::from(budget.poseidon_cost_coefficient_a),
            poseidon_cost_coefficient_c: BigInt::from(budget.poseidon_cost_coefficient_c),
            get_remaining_compute_units_cost: BigInt::from(budget.get_remaining_compute_units_cost),
            alt_bn128_g1_compress: BigInt::from(budget.alt_bn128_g1_compress),
            alt_bn128_g1_decompress: BigInt::from(budget.alt_bn128_g1_decompress),
            alt_bn128_g2_compress: BigInt::from(budget.alt_bn128_g2_compress),
            alt_bn128_g2_decompress: BigInt::from(budget.alt_bn128_g2_decompress),
            bls12_381_g1_add_cost: BigInt::from(budget.bls12_381_g1_add_cost),
            bls12_381_g2_add_cost: BigInt::from(budget.bls12_381_g2_add_cost),
            bls12_381_g1_subtract_cost: BigInt::from(budget.bls12_381_g1_subtract_cost),
            bls12_381_g2_subtract_cost: BigInt::from(budget.bls12_381_g2_subtract_cost),
            bls12_381_g1_multiply_cost: BigInt::from(budget.bls12_381_g1_multiply_cost),
            bls12_381_g2_multiply_cost: BigInt::from(budget.bls12_381_g2_multiply_cost),
            bls12_381_g1_decompress_cost: BigInt::from(budget.bls12_381_g1_decompress_cost),
            bls12_381_g2_decompress_cost: BigInt::from(budget.bls12_381_g2_decompress_cost),
            bls12_381_g1_validate_cost: BigInt::from(budget.bls12_381_g1_validate_cost),
            bls12_381_g2_validate_cost: BigInt::from(budget.bls12_381_g2_validate_cost),
            bls12_381_one_pair_cost: BigInt::from(budget.bls12_381_one_pair_cost),
            bls12_381_additional_pair_cost: BigInt::from(budget.bls12_381_additional_pair_cost),
        }
    }

    pub(crate) fn to_solana(&self) -> Result<SolanaComputeBudget> {
        let config = self;
        let mut budget = SolanaComputeBudget::new_with_defaults(false);
        assign_fields! {
            budget, config;
            bigint_to_u64: compute_unit_limit => "computeUnitLimit",
            bigint_to_u64: log_64_units => "log64Units",
            bigint_to_u64: create_program_address_units => "createProgramAddressUnits",
            bigint_to_u64: invoke_units => "invokeUnits",
            bigint_to_usize: max_instruction_stack_depth => "maxInstructionStackDepth",
            bigint_to_usize: max_instruction_trace_length => "maxInstructionTraceLength",
            bigint_to_u64: sha256_base_cost => "sha256BaseCost",
            bigint_to_u64: sha256_byte_cost => "sha256ByteCost",
            bigint_to_u64: sha256_max_slices => "sha256MaxSlices",
            bigint_to_usize: max_call_depth => "maxCallDepth",
            bigint_to_usize: stack_frame_size => "stackFrameSize",
            bigint_to_u64: log_pubkey_units => "logPubkeyUnits",
            bigint_to_u64: cpi_bytes_per_unit => "cpiBytesPerUnit",
            bigint_to_u64: sysvar_base_cost => "sysvarBaseCost",
            bigint_to_u64: secp256k1_recover_cost => "secp256k1RecoverCost",
            bigint_to_u64: syscall_base_cost => "syscallBaseCost",
            bigint_to_u64: curve25519_edwards_validate_point_cost => "curve25519EdwardsValidatePointCost",
            bigint_to_u64: curve25519_edwards_add_cost => "curve25519EdwardsAddCost",
            bigint_to_u64: curve25519_edwards_subtract_cost => "curve25519EdwardsSubtractCost",
            bigint_to_u64: curve25519_edwards_multiply_cost => "curve25519EdwardsMultiplyCost",
            bigint_to_u64: curve25519_edwards_msm_base_cost => "curve25519EdwardsMsmBaseCost",
            bigint_to_u64: curve25519_edwards_msm_incremental_cost => "curve25519EdwardsMsmIncrementalCost",
            bigint_to_u64: curve25519_ristretto_validate_point_cost => "curve25519RistrettoValidatePointCost",
            bigint_to_u64: curve25519_ristretto_add_cost => "curve25519RistrettoAddCost",
            bigint_to_u64: curve25519_ristretto_subtract_cost => "curve25519RistrettoSubtractCost",
            bigint_to_u64: curve25519_ristretto_multiply_cost => "curve25519RistrettoMultiplyCost",
            bigint_to_u64: curve25519_ristretto_msm_base_cost => "curve25519RistrettoMsmBaseCost",
            bigint_to_u64: curve25519_ristretto_msm_incremental_cost => "curve25519RistrettoMsmIncrementalCost",
            bigint_to_u32: heap_size => "heapSize",
            bigint_to_u64: heap_cost => "heapCost",
            bigint_to_u64: mem_op_base_cost => "memOpBaseCost",
            bigint_to_u64: alt_bn128_g1_addition_cost => "altBn128G1AdditionCost",
            bigint_to_u64: alt_bn128_g2_addition_cost => "altBn128G2AdditionCost",
            bigint_to_u64: alt_bn128_g1_multiplication_cost => "altBn128G1MultiplicationCost",
            bigint_to_u64: alt_bn128_g2_multiplication_cost => "altBn128G2MultiplicationCost",
            bigint_to_u64: alt_bn128_pairing_one_pair_cost_first => "altBn128PairingOnePairCostFirst",
            bigint_to_u64: alt_bn128_pairing_one_pair_cost_other => "altBn128PairingOnePairCostOther",
            bigint_to_u64: big_modular_exponentiation_base_cost => "bigModularExponentiationBaseCost",
            bigint_to_u64: big_modular_exponentiation_cost_divisor => "bigModularExponentiationCostDivisor",
            bigint_to_u64: poseidon_cost_coefficient_a => "poseidonCostCoefficientA",
            bigint_to_u64: poseidon_cost_coefficient_c => "poseidonCostCoefficientC",
            bigint_to_u64: get_remaining_compute_units_cost => "getRemainingComputeUnitsCost",
            bigint_to_u64: alt_bn128_g1_compress => "altBn128G1Compress",
            bigint_to_u64: alt_bn128_g1_decompress => "altBn128G1Decompress",
            bigint_to_u64: alt_bn128_g2_compress => "altBn128G2Compress",
            bigint_to_u64: alt_bn128_g2_decompress => "altBn128G2Decompress",
            bigint_to_u64: bls12_381_g1_add_cost => "bls12381G1AddCost",
            bigint_to_u64: bls12_381_g2_add_cost => "bls12381G2AddCost",
            bigint_to_u64: bls12_381_g1_subtract_cost => "bls12381G1SubtractCost",
            bigint_to_u64: bls12_381_g2_subtract_cost => "bls12381G2SubtractCost",
            bigint_to_u64: bls12_381_g1_multiply_cost => "bls12381G1MultiplyCost",
            bigint_to_u64: bls12_381_g2_multiply_cost => "bls12381G2MultiplyCost",
            bigint_to_u64: bls12_381_g1_decompress_cost => "bls12381G1DecompressCost",
            bigint_to_u64: bls12_381_g2_decompress_cost => "bls12381G2DecompressCost",
            bigint_to_u64: bls12_381_g1_validate_cost => "bls12381G1ValidateCost",
            bigint_to_u64: bls12_381_g2_validate_cost => "bls12381G2ValidateCost",
            bigint_to_u64: bls12_381_one_pair_cost => "bls12381OnePairCost",
            bigint_to_u64: bls12_381_additional_pair_cost => "bls12381AdditionalPairCost",
        }
        Ok(budget)
    }
}
