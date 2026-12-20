//! Node.js (napi) bindings for naclac's litesvm test provider. The transaction
//! and account methods delegate to `naclac_client::NaclacProvider`, the same
//! litesvm backend the Rust provider uses, and the surface is RPC-shaped and
//! SDK-agnostic (base58 addresses, raw wire-format transaction bytes) so both
//! `@solana/kit`- and `@solana/web3.js`-based clients can front it. The
//! configuration, sysvar and snapshot methods act on the litesvm instance that
//! provider owns.

use {
    crate::{
        budget::ComputeBudget,
        convert::{
            bigint_to_u64, bigint_to_usize, number_to_i64, parse_address, parse_signature,
            to_napi_err,
        },
        failure::{failure_logs, throw_failure},
        features::FeatureSet,
        mints::add_native_mints,
        sysvars::{
            slot_hashes_from_entries, slot_hashes_to_entries, stake_history_from_items,
            stake_history_to_items, Clock, EpochRewards, EpochSchedule, Rent, SlotHashEntry,
            SlotHistory, SlotHistoryCheck, StakeHistoryItem,
        },
    },
    litesvm::LiteSVM,
    naclac_client::{ClientBackend, NaclacClientError, NaclacProvider, NaclacTransactionMetadata},
    napi::bindgen_prelude::{
        BigInt, Buffer, Env, Error, FnArgs, FunctionRef, ObjectFinalize, Result,
    },
    napi_derive::napi,
    solana_clock::Clock as SolanaClock,
    solana_epoch_rewards::EpochRewards as SolanaEpochRewards,
    solana_epoch_schedule::EpochSchedule as SolanaEpochSchedule,
    solana_keypair::Keypair,
    solana_last_restart_slot::LastRestartSlot,
    solana_rent::Rent as SolanaRent,
    solana_slot_hashes::SlotHashes,
    solana_slot_history::SlotHistory as SolanaSlotHistory,
    solana_stake_history::StakeHistory as SolanaStakeHistory,
    solana_transaction::versioned::VersionedTransaction,
    std::{
        collections::HashMap,
        fs,
        sync::{
            atomic::{AtomicI64, AtomicU32, Ordering},
            Arc, Mutex, MutexGuard,
        },
    },
};

mod budget;
mod convert;
mod failure;
mod features;
mod mints;
mod sysvars;

type LogsArgs = FnArgs<(String, Vec<String>, String, BigInt, Option<String>)>;

/// `(programId, logs, signature, slot, err)`: the fields a real
/// `logsSubscribe` push notification carries, in the order the TypeScript
/// client's event decoding reads them. `err` is `null` for a transaction that
/// succeeded.
type LogsCallback = FunctionRef<LogsArgs, ()>;

type Listeners = HashMap<u32, (String, Arc<LogsCallback>)>;

/// What V8 is told one instance weighs, so the garbage collector runs while
/// many short-lived instances pile up.
const EXTERNAL_MEMORY_HINT_BYTES: i64 = 16 * 1024 * 1024;

const POISONED_SVM: &str = "The litesvm state was poisoned by a panic. Create a new LiteSvm.";
const POISONED_LISTENERS: &str = "A logs listener panicked. Create a new LiteSvm.";
const NO_NEWEST_SLOT: &str = "The slot history has no newest slot: nextSlot is 0.";

fn size_hint(len: u64) -> Result<i64> {
    i64::try_from(len).map_err(to_napi_err)
}

fn to_send_transaction_result(meta: NaclacTransactionMetadata) -> SendTransactionResult {
    SendTransactionResult {
        signature: meta.signature.to_string(),
        logs: meta.logs,
        compute_units_consumed: BigInt::from(meta.compute_units_consumed),
        inner_instructions: meta.inner_instructions.map(|calls| {
            calls
                .into_iter()
                .map(|call| InnerInstructionResult {
                    outer_index: call.outer_index as u32,
                    stack_height: u32::from(call.stack_height),
                    program_id: call.program_id.to_string(),
                    accounts: call.accounts.iter().map(|a| a.to_string()).collect(),
                    data: Buffer::from(call.data),
                })
                .collect()
        }),
    }
}

fn decode_transaction(wire_bytes: &Buffer) -> Result<VersionedTransaction> {
    let bytes: &[u8] = wire_bytes.as_ref();
    wincode::deserialize_exact(bytes)
        .map_err(|e| to_napi_err(format!("Failed to deserialize transaction: {e}")))
}

fn deliver(env: &Env, callback: &LogsCallback, args: LogsArgs) -> Result<()> {
    let function = callback.borrow_back(env)?;
    function.call(args)
}

#[napi(object)]
pub struct AccountInfoResult {
    pub lamports: BigInt,
    pub owner: String,
    pub data: Buffer,
    pub executable: bool,
    pub rent_epoch: BigInt,
}

#[napi(object)]
pub struct LatestBlockhashResult {
    pub blockhash: String,
}

/// One CPI-invoked instruction with its account keys already resolved to
/// base58 addresses. Mirrors `naclac_client::NaclacInnerInstruction`.
#[napi(object)]
pub struct InnerInstructionResult {
    pub outer_index: u32,
    pub stack_height: u32,
    pub program_id: String,
    pub accounts: Vec<String>,
    pub data: Buffer,
}

#[napi(object)]
pub struct SendTransactionResult {
    pub signature: String,
    pub logs: Vec<String>,
    pub compute_units_consumed: BigInt,
    /// Absent when the backend couldn't supply inner instructions (which is
    /// different from present-and-empty: the transaction made no CPIs).
    pub inner_instructions: Option<Vec<InnerInstructionResult>>,
}

#[napi(object)]
pub struct ProgramAccountResult {
    pub pubkey: String,
    pub data: Buffer,
    pub lamports: BigInt,
    pub owner: String,
    pub executable: bool,
    pub rent_epoch: BigInt,
}

#[napi(object)]
pub struct TokenBalanceResult {
    pub amount: BigInt,
    pub decimals: u8,
}

#[napi(js_name = "LiteSvm", custom_finalize)]
pub struct LiteSvm {
    inner: NaclacProvider,
    svm: Arc<Mutex<LiteSVM>>,
    listeners: Mutex<Listeners>,
    next_listener_id: AtomicU32,
    charged_bytes: AtomicI64,
}

impl ObjectFinalize for LiteSvm {
    fn finalize(self, env: Env) -> Result<()> {
        let charged = self.charged_bytes.load(Ordering::SeqCst);
        if charged > 0 {
            env.adjust_external_memory(-charged)?;
        }
        Ok(())
    }
}

impl LiteSvm {
    fn lock_svm(&self) -> Result<MutexGuard<'_, LiteSVM>> {
        self.svm.lock().map_err(|_| to_napi_err(POISONED_SVM))
    }

    /// Applies one of litesvm's consuming `with_*` configuration methods to
    /// the live instance, which is how litesvm supports changing its settings.
    /// The instance's state carries over.
    fn reconfigure(&self, configure: impl FnOnce(LiteSVM) -> LiteSVM) -> Result<()> {
        let mut svm = self.lock_svm()?;
        let current = std::mem::take(&mut *svm);
        *svm = configure(current);
        Ok(())
    }

    fn lock_listeners(&self) -> Result<MutexGuard<'_, Listeners>> {
        self.listeners
            .lock()
            .map_err(|_| to_napi_err(POISONED_LISTENERS))
    }

    fn charge(&self, env: &Env, bytes: i64) -> Result<()> {
        if bytes > 0 {
            env.adjust_external_memory(bytes)?;
            self.charged_bytes.fetch_add(bytes, Ordering::SeqCst);
        }
        Ok(())
    }

    fn current_slot(&self) -> Result<u64> {
        Ok(self.lock_svm()?.get_sysvar::<SolanaClock>().slot)
    }

    fn slot_history(&self) -> Result<SolanaSlotHistory> {
        Ok(self.lock_svm()?.get_sysvar::<SolanaSlotHistory>())
    }

    /// Announces a processed transaction to every listener whose program
    /// appears as an invoke target in `logs`, whether the transaction
    /// succeeded (`err` is `None`) or failed. Every matching listener is
    /// called even if an earlier one throws; the first exception is returned
    /// for the caller to surface once the transaction's own result is known.
    fn notify_logs_listeners(
        &self,
        env: &Env,
        logs: &[String],
        signature: &str,
        err: Option<&str>,
    ) -> Result<Option<Error>> {
        let matching: Vec<(String, Arc<LogsCallback>)> = {
            let listeners = self.lock_listeners()?;
            listeners
                .values()
                .filter(|(program_id, _)| {
                    let invoke_prefix = format!("Program {} invoke", program_id);
                    logs.iter().any(|line| line.starts_with(&invoke_prefix))
                })
                .map(|(program_id, callback)| (program_id.clone(), Arc::clone(callback)))
                .collect()
        };
        if matching.is_empty() {
            return Ok(None);
        }
        let slot = self.current_slot()?;
        let mut first_error = None;
        for (program_id, callback) in matching {
            let logs = logs.to_vec();
            let signature = signature.to_string();
            let slot = BigInt::from(slot);
            let err = err.map(str::to_string);
            let args = FnArgs::from((program_id, logs, signature, slot, err));
            if let Err(error) = deliver(env, &callback, args) {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
        Ok(first_error)
    }
}

#[napi]
impl LiteSvm {
    /// `payer_bytes` is the standard 64-byte `[secret(32) || public(32)]`
    /// ed25519-dalek "keypair bytes" layout — the same format Solana
    /// keypair JSON files already use, so callers can just
    /// `Uint8Array.from(JSON.parse(fs.readFileSync(...)))` and pass that
    /// straight through, matching `loadNodeWallet`'s existing shape.
    #[napi(constructor)]
    pub fn new(env: Env, payer_bytes: Buffer) -> Result<Self> {
        let bytes: &[u8] = payer_bytes.as_ref();
        let keypair = Keypair::try_from(bytes)
            .map_err(|e| to_napi_err(format!("Invalid payer keypair bytes: {e}")))?;
        let inner = NaclacProvider::new_litesvm(keypair).map_err(to_napi_err)?;
        let svm = match &inner.backend {
            ClientBackend::LiteSVM(svm) => Arc::clone(svm),
            ClientBackend::Rpc(_) | ClientBackend::Custom(_) => {
                return Err(to_napi_err("A litesvm provider must run on litesvm."));
            }
        };
        let instance = Self {
            inner,
            svm,
            listeners: Mutex::new(HashMap::new()),
            next_listener_id: AtomicU32::new(1),
            charged_bytes: AtomicI64::new(0),
        };
        instance.charge(&env, EXTERNAL_MEMORY_HINT_BYTES)?;
        Ok(instance)
    }

    /// Registers `callback` to fire synchronously, in-process, the instant a
    /// transaction mentioning `program_id` is processed by `sendTransaction`,
    /// whether it succeeds or fails; there is no background validator to
    /// subscribe to. `err` is `null` on success and the failure text on a
    /// failed transaction. `slot` is the instance's current clock slot.
    /// Returns a listener id for `removeLogsListener`.
    #[napi]
    pub fn add_logs_listener(&self, program_id: String, callback: LogsCallback) -> Result<u32> {
        let id = self.next_listener_id.fetch_add(1, Ordering::SeqCst);
        self.lock_listeners()?
            .insert(id, (program_id, Arc::new(callback)));
        Ok(id)
    }

    #[napi]
    pub fn remove_logs_listener(&self, listener_id: u32) -> Result<()> {
        self.lock_listeners()?.remove(&listener_id);
        Ok(())
    }

    #[napi]
    pub fn get_account_info(&self, address: String) -> Result<Option<AccountInfoResult>> {
        let addr = parse_address(&address)?;
        match self.inner.get_account(&addr) {
            Ok(account) => Ok(Some(AccountInfoResult {
                lamports: BigInt::from(account.lamports),
                owner: account.owner.to_string(),
                data: Buffer::from(account.data),
                executable: account.executable,
                rent_epoch: BigInt::from(account.rent_epoch),
            })),
            Err(NaclacClientError::AccountNotFound(_)) => Ok(None),
            Err(e) => Err(to_napi_err(e)),
        }
    }

    #[napi]
    pub fn get_balance(&self, address: String) -> Result<BigInt> {
        let addr = parse_address(&address)?;
        let balance = self.inner.get_balance(&addr).map_err(to_napi_err)?;
        Ok(BigInt::from(balance))
    }

    #[napi]
    pub fn get_latest_blockhash(&self) -> Result<LatestBlockhashResult> {
        let hash = self.inner.get_latest_blockhash().map_err(to_napi_err)?;
        Ok(LatestBlockhashResult {
            blockhash: hash.to_string(),
        })
    }

    #[napi]
    pub fn get_minimum_balance_for_rent_exemption(&self, size: BigInt) -> Result<BigInt> {
        let size = bigint_to_usize(&size, "size")?;
        let lamports = self
            .inner
            .get_minimum_balance_for_rent_exemption(size)
            .map_err(to_napi_err)?;
        Ok(BigInt::from(lamports))
    }

    /// `wire_bytes` is a fully-signed transaction already serialized to
    /// Solana's standard wire format — exactly what
    /// `getBase64EncodedWireTransaction` (kit) or `.serialize()` (web3.js)
    /// already produce, so callers on either SDK can pass the same bytes
    /// straight through with no naclac-specific conversion. litesvm
    /// executes and finalizes synchronously — there is no separate
    /// "confirm" step to wait for once this returns.
    ///
    /// A failed transaction throws an `Error` whose `logs` and
    /// `customProgramErrorCode` properties carry the failure's details. A
    /// logs listener that throws does not stop the others: on success its
    /// exception is thrown after the transaction has committed, and on failure
    /// it is attached to the thrown error as `listenerError`.
    #[napi]
    pub fn send_transaction(&self, env: Env, wire_bytes: Buffer) -> Result<SendTransactionResult> {
        let vtx = decode_transaction(&wire_bytes)?;
        match self.inner.send_transaction(&vtx, None) {
            Ok(meta) => {
                let signature = meta.signature.to_string();
                let announced = self.notify_logs_listeners(&env, &meta.logs, &signature, None)?;
                if let Some(listener_error) = announced {
                    return Err(listener_error);
                }
                Ok(to_send_transaction_result(meta))
            }
            Err(error) => {
                let logs = failure_logs(&error);
                let first_signature = vtx.signatures.first();
                let mut listener_error = None;
                if let (Some(logs), Some(signature)) = (logs, first_signature) {
                    let signature = signature.to_string();
                    let message = error.to_string();
                    listener_error =
                        self.notify_logs_listeners(&env, logs, &signature, Some(&message))?;
                }
                Err(throw_failure(&env, &error, listener_error))
            }
        }
    }

    /// Forces the next `getLatestBlockhash()` to return a fresh blockhash.
    /// litesvm's blockhash doesn't advance on its own the way a real
    /// cluster's does every ~400ms — sending two otherwise-identical
    /// transactions back-to-back under the same blockhash produces the
    /// same signature, which litesvm correctly rejects as already-processed
    /// (real replay protection, not a bug). Call this between them.
    #[napi]
    pub fn expire_blockhash(&self) -> Result<()> {
        self.inner.expire_blockhash().map_err(to_napi_err)
    }

    /// Sets an account's lamport balance directly, bypassing normal transfer
    /// execution (and its rent-exemption rule) — `airdrop` goes through a
    /// real System Program transfer, which the runtime rejects if it would
    /// leave a new account underfunded.
    #[napi]
    pub fn set_account_lamports(&self, address: String, lamports: BigInt) -> Result<()> {
        let addr = parse_address(&address)?;
        let amount = bigint_to_u64(&lamports, "lamports")?;
        self.inner
            .set_account_lamports(&addr, amount)
            .map_err(to_napi_err)
    }

    #[napi]
    pub fn set_clock_unix_timestamp(&self, unix_timestamp: f64) -> Result<()> {
        let unix_timestamp = number_to_i64(unix_timestamp, "unixTimestamp")?;
        self.inner
            .set_clock_unix_timestamp(unix_timestamp)
            .map_err(to_napi_err)
    }

    /// Directly injects an account into ledger state — data, owner, and
    /// lamports all explicitly controlled — bypassing normal account
    /// creation entirely.
    #[napi]
    pub fn set_account(
        &self,
        env: Env,
        address: String,
        data: Buffer,
        owner: String,
        lamports: BigInt,
    ) -> Result<()> {
        let addr = parse_address(&address)?;
        let owner_addr = parse_address(&owner)?;
        let amount = bigint_to_u64(&lamports, "lamports")?;
        self.inner
            .set_account(&addr, data.to_vec(), &owner_addr, amount)
            .map_err(to_napi_err)?;
        self.charge(&env, size_hint(data.len() as u64)?)
    }

    /// Runs a transaction without committing any state changes. A failure
    /// throws the same `Error` as `sendTransaction`.
    #[napi]
    pub fn simulate_transaction(
        &self,
        env: Env,
        wire_bytes: Buffer,
    ) -> Result<SendTransactionResult> {
        let vtx = decode_transaction(&wire_bytes)?;
        match self.inner.simulate_transaction(&vtx, None) {
            Ok(meta) => Ok(to_send_transaction_result(meta)),
            Err(error) => Err(throw_failure(&env, &error, None)),
        }
    }

    /// Looks up an already-processed transaction by its base58 signature —
    /// used to fetch a confirmed transaction's logs after the fact. A
    /// transaction that failed throws the same `Error` as `sendTransaction`.
    #[napi]
    pub fn get_transaction(&self, env: Env, signature: String) -> Result<SendTransactionResult> {
        let sig = parse_signature(&signature)?;
        match self.inner.get_transaction(&sig) {
            Ok(meta) => Ok(to_send_transaction_result(meta)),
            Err(error) => Err(throw_failure(&env, &error, None)),
        }
    }

    /// `(amount, decimals)` for an SPL Token or Token-2022 account.
    #[napi]
    pub fn get_token_account_balance(&self, address: String) -> Result<TokenBalanceResult> {
        let addr = parse_address(&address)?;
        let (amount, decimals) = self.inner.get_token_balance(&addr).map_err(to_napi_err)?;
        Ok(TokenBalanceResult {
            amount: BigInt::from(amount),
            decimals,
        })
    }

    #[napi]
    pub fn airdrop(&self, address: String, lamports: BigInt) -> Result<()> {
        let addr = parse_address(&address)?;
        let amount = bigint_to_u64(&lamports, "lamports")?;
        self.inner.airdrop(&addr, amount).map_err(to_napi_err)?;
        Ok(())
    }

    /// Loads a program's compiled `.so` (already built, e.g. via
    /// `naclac build`) into this litesvm instance at `program_id`. For
    /// programs outside this workspace (a CPI target built locally but not
    /// part of this project) — the workspace's own program(s) are already
    /// auto-loaded when this provider was constructed.
    #[napi]
    pub fn add_program(&self, env: Env, program_id: String, so_path: String) -> Result<()> {
        let addr = parse_address(&program_id)?;
        self.inner
            .add_program(&addr, &so_path)
            .map_err(to_napi_err)?;
        let len = fs::metadata(&so_path).map_err(to_napi_err)?.len();
        self.charge(&env, size_hint(len)?)
    }

    /// Loads a program from its compiled bytes under the upgradeable loader.
    #[napi]
    pub fn add_program_from_bytes(
        &self,
        env: Env,
        program_id: String,
        program_bytes: Buffer,
    ) -> Result<()> {
        let addr = parse_address(&program_id)?;
        let bytes: &[u8] = program_bytes.as_ref();
        self.lock_svm()?
            .add_program(addr, bytes)
            .map_err(to_napi_err)?;
        self.charge(&env, size_hint(bytes.len() as u64)?)
    }

    /// Loads a program from its compiled bytes under `loader_id`, to match
    /// the compute units a program costs on the loader it is deployed with.
    #[napi]
    pub fn add_program_with_loader(
        &self,
        env: Env,
        program_id: String,
        program_bytes: Buffer,
        loader_id: String,
    ) -> Result<()> {
        let addr = parse_address(&program_id)?;
        let loader = parse_address(&loader_id)?;
        let bytes: &[u8] = program_bytes.as_ref();
        self.lock_svm()?
            .add_program_with_loader(addr, bytes, loader)
            .map_err(to_napi_err)?;
        self.charge(&env, size_hint(bytes.len() as u64)?)
    }

    /// Fetches a deployed program's executable bytes from a live cluster
    /// (e.g. mainnet) and loads them into this litesvm instance — for CPI
    /// targets that live on a real network rather than in this workspace.
    /// Cached process-wide and retried on transient failure, same as the
    /// Rust `NaclacProvider`.
    #[napi]
    pub fn add_program_from_cluster(&self, program_id: String, cluster_url: String) -> Result<()> {
        let addr = parse_address(&program_id)?;
        self.inner
            .add_program_from_cluster(&addr, &cluster_url)
            .map_err(to_napi_err)?;
        Ok(())
    }

    /// Every account `program_id` owns, with the full account info a real
    /// RPC's `getProgramAccounts` returns. The instance always runs on
    /// litesvm; the RPC clusters are queried over RPC by the TypeScript client.
    #[napi]
    pub fn get_program_accounts(&self, program_id: String) -> Result<Vec<ProgramAccountResult>> {
        let addr = parse_address(&program_id)?;
        let svm = self.lock_svm()?;
        Ok(svm
            .get_program_accounts(&addr)
            .into_iter()
            .map(|(pk, account)| ProgramAccountResult {
                pubkey: pk.to_string(),
                data: Buffer::from(account.data),
                lamports: BigInt::from(account.lamports),
                owner: account.owner.to_string(),
                executable: account.executable,
                rent_epoch: BigInt::from(account.rent_epoch),
            })
            .collect())
    }

    /// Writes the full state (accounts, sysvars, feature set, transaction
    /// history) to `path`.
    #[napi]
    pub fn save_to_file(&self, path: String) -> Result<()> {
        let svm = self.lock_svm()?;
        litesvm_persistence::save_to_file(&svm, path)
            .map_err(|e| to_napi_err(format!("Failed to save snapshot: {e}")))
    }

    /// Serializes the full state (accounts, sysvars, feature set, transaction
    /// history) to bytes.
    #[napi]
    pub fn to_bytes(&self) -> Result<Buffer> {
        let svm = self.lock_svm()?;
        let bytes = litesvm_persistence::to_bytes(&svm)
            .map_err(|e| to_napi_err(format!("Failed to serialize snapshot: {e}")))?;
        Ok(Buffer::from(bytes))
    }

    /// Replaces this instance's state with the snapshot at `path`. The payer
    /// is not re-funded: it must already exist in the snapshot.
    #[napi]
    pub fn restore_from_file(&self, env: Env, path: String) -> Result<()> {
        let restored = litesvm_persistence::load_from_file(path.clone())
            .map_err(|e| to_napi_err(format!("Failed to load snapshot: {e}")))?;
        let len = fs::metadata(&path).map_err(to_napi_err)?.len();
        *self.lock_svm()? = restored;
        self.charge(&env, size_hint(len)?)
    }

    /// Replaces this instance's state with the snapshot in `bytes`. The payer
    /// is not re-funded: it must already exist in the snapshot.
    #[napi]
    pub fn restore_from_bytes(&self, env: Env, bytes: Buffer) -> Result<()> {
        let snapshot: &[u8] = bytes.as_ref();
        let restored = litesvm_persistence::from_bytes(snapshot)
            .map_err(|e| to_napi_err(format!("Failed to load snapshot: {e}")))?;
        *self.lock_svm()? = restored;
        self.charge(&env, size_hint(snapshot.len() as u64)?)
    }

    #[napi]
    pub fn warp_to_slot(&self, slot: BigInt) -> Result<()> {
        let slot = bigint_to_u64(&slot, "slot")?;
        self.lock_svm()?.warp_to_slot(slot);
        Ok(())
    }

    #[napi]
    pub fn get_clock(&self) -> Result<Clock> {
        let clock = self.lock_svm()?.get_sysvar::<SolanaClock>();
        Ok(Clock::from_solana(&clock))
    }

    #[napi]
    pub fn set_clock(&self, clock: Clock) -> Result<()> {
        let clock = clock.to_solana()?;
        self.lock_svm()?.set_sysvar(&clock);
        Ok(())
    }

    #[napi]
    pub fn get_rent(&self) -> Result<Rent> {
        let rent = self.lock_svm()?.get_sysvar::<SolanaRent>();
        Ok(Rent {
            lamports_per_byte: BigInt::from(rent.lamports_per_byte),
        })
    }

    #[napi]
    pub fn set_rent(&self, rent: Rent) -> Result<()> {
        let lamports_per_byte = bigint_to_u64(&rent.lamports_per_byte, "rent.lamportsPerByte")?;
        let mut svm = self.lock_svm()?;
        let mut sysvar = svm.get_sysvar::<SolanaRent>();
        sysvar.lamports_per_byte = lamports_per_byte;
        svm.set_sysvar(&sysvar);
        Ok(())
    }

    #[napi]
    pub fn get_epoch_schedule(&self) -> Result<EpochSchedule> {
        let schedule = self.lock_svm()?.get_sysvar::<SolanaEpochSchedule>();
        Ok(EpochSchedule::from_solana(&schedule))
    }

    #[napi]
    pub fn set_epoch_schedule(&self, schedule: EpochSchedule) -> Result<()> {
        let schedule = schedule.to_solana()?;
        self.lock_svm()?.set_sysvar(&schedule);
        Ok(())
    }

    #[napi]
    pub fn get_epoch_rewards(&self) -> Result<EpochRewards> {
        let rewards = self.lock_svm()?.get_sysvar::<SolanaEpochRewards>();
        Ok(EpochRewards::from_solana(&rewards))
    }

    #[napi]
    pub fn set_epoch_rewards(&self, rewards: EpochRewards) -> Result<()> {
        let rewards = rewards.to_solana()?;
        self.lock_svm()?.set_sysvar(&rewards);
        Ok(())
    }

    #[napi]
    pub fn get_last_restart_slot(&self) -> Result<u64> {
        let sysvar = self.lock_svm()?.get_sysvar::<LastRestartSlot>();
        Ok(sysvar.last_restart_slot)
    }

    #[napi]
    pub fn set_last_restart_slot(&self, slot: BigInt) -> Result<()> {
        let sysvar = LastRestartSlot {
            last_restart_slot: bigint_to_u64(&slot, "slot")?,
        };
        self.lock_svm()?.set_sysvar(&sysvar);
        Ok(())
    }

    #[napi]
    pub fn get_slot_hashes(&self) -> Result<Vec<SlotHashEntry>> {
        let hashes = self.lock_svm()?.get_sysvar::<SlotHashes>();
        Ok(slot_hashes_to_entries(&hashes))
    }

    #[napi]
    pub fn set_slot_hashes(&self, hashes: Vec<SlotHashEntry>) -> Result<()> {
        let hashes = slot_hashes_from_entries(&hashes)?;
        self.lock_svm()?.set_sysvar(&hashes);
        Ok(())
    }

    #[napi]
    pub fn get_slot_history(&self) -> Result<SlotHistory> {
        Ok(SlotHistory::from_solana(&self.slot_history()?))
    }

    #[napi]
    pub fn set_slot_history(&self, history: SlotHistory) -> Result<()> {
        let history = history.to_solana()?;
        self.lock_svm()?.set_sysvar(&history);
        Ok(())
    }

    /// Records `slot` in the slot history sysvar.
    #[napi]
    pub fn slot_history_add(&self, slot: BigInt) -> Result<()> {
        let slot = bigint_to_u64(&slot, "slot")?;
        let mut svm = self.lock_svm()?;
        let mut history = svm.get_sysvar::<SolanaSlotHistory>();
        history.add(slot);
        svm.set_sysvar(&history);
        Ok(())
    }

    /// Where `slot` sits relative to the slot history. Errors when the history's
    /// `nextSlot` is 0, which has no newest slot.
    #[napi]
    pub fn slot_history_check(&self, slot: BigInt) -> Result<SlotHistoryCheck> {
        let slot = bigint_to_u64(&slot, "slot")?;
        let history = self.slot_history()?;
        if history.next_slot == 0 {
            return Err(to_napi_err(NO_NEWEST_SLOT));
        }
        Ok(SlotHistoryCheck::from(history.check(slot)))
    }

    #[napi]
    pub fn slot_history_oldest(&self) -> Result<u64> {
        Ok(self.slot_history()?.oldest())
    }

    /// The newest slot in the slot history. Errors when `nextSlot` is 0.
    #[napi]
    pub fn slot_history_newest(&self) -> Result<u64> {
        let history = self.slot_history()?;
        match history.next_slot.checked_sub(1) {
            Some(newest) => Ok(newest),
            None => Err(to_napi_err(NO_NEWEST_SLOT)),
        }
    }

    #[napi]
    pub fn get_stake_history(&self) -> Result<Vec<StakeHistoryItem>> {
        let history = self.lock_svm()?.get_sysvar::<SolanaStakeHistory>();
        Ok(stake_history_to_items(&history))
    }

    #[napi]
    pub fn set_stake_history(&self, items: Vec<StakeHistoryItem>) -> Result<()> {
        let history = stake_history_from_items(&items)?;
        self.lock_svm()?.set_sysvar(&history);
        Ok(())
    }

    /// The compute budget set with `setComputeBudget`, or `null` when
    /// litesvm's default budget is in effect.
    #[napi]
    pub fn get_compute_budget(&self) -> Result<Option<ComputeBudget>> {
        let budget = self.lock_svm()?.get_compute_budget();
        Ok(budget.map(|budget| ComputeBudget::from_solana(&budget)))
    }

    #[napi]
    pub fn set_compute_budget(&self, budget: ComputeBudget) -> Result<()> {
        let budget = budget.to_solana()?;
        self.reconfigure(|svm| svm.with_compute_budget(budget))
    }

    #[napi]
    pub fn get_sigverify(&self) -> Result<bool> {
        Ok(self.lock_svm()?.get_sigverify())
    }

    /// Turns transaction signature verification on or off.
    #[napi]
    pub fn set_sigverify(&self, sigverify: bool) -> Result<()> {
        self.reconfigure(|svm| svm.with_sigverify(sigverify))
    }

    /// Turns the recent-blockhash check on or off.
    #[napi]
    pub fn set_blockhash_check(&self, check: bool) -> Result<()> {
        self.reconfigure(|svm| svm.with_blockhash_check(check))
    }

    /// Resets the sysvars to litesvm's defaults.
    #[napi]
    pub fn set_sysvars(&self) -> Result<()> {
        self.reconfigure(LiteSVM::with_sysvars)
    }

    /// Installs `feature_set`, which decides the runtime behaviour litesvm
    /// emulates.
    #[napi]
    pub fn set_feature_set(&self, feature_set: &FeatureSet) -> Result<()> {
        let features = feature_set.inner.clone();
        self.reconfigure(|svm| svm.with_feature_set(features))
    }

    /// Reloads litesvm's builtin programs.
    #[napi]
    pub fn set_builtins(&self) -> Result<()> {
        self.reconfigure(LiteSVM::with_builtins)
    }

    /// Sets the lamports in litesvm's internal airdrop account.
    #[napi]
    pub fn set_lamports(&self, lamports: BigInt) -> Result<()> {
        let lamports = bigint_to_u64(&lamports, "lamports")?;
        self.reconfigure(|svm| svm.with_lamports(lamports))
    }

    /// Reloads the standard SPL programs.
    #[napi]
    pub fn set_default_programs(&self) -> Result<()> {
        self.reconfigure(LiteSVM::with_default_programs)
    }

    /// Sets how many transactions the history keeps. 0 disables the history,
    /// which lets an identical transaction be sent again.
    #[napi]
    pub fn set_transaction_history(&self, capacity: BigInt) -> Result<()> {
        let capacity = bigint_to_usize(&capacity, "capacity")?;
        self.reconfigure(|svm| svm.with_transaction_history(capacity))
    }

    /// Caps the bytes of program log output a transaction keeps; `null`
    /// removes the cap.
    #[napi]
    pub fn set_log_bytes_limit(&self, limit: Option<BigInt>) -> Result<()> {
        let limit = limit.map(|v| bigint_to_usize(&v, "limit")).transpose()?;
        self.reconfigure(|svm| svm.with_log_bytes_limit(limit))
    }

    /// Loads the precompile programs.
    #[napi]
    pub fn set_precompiles(&self) -> Result<()> {
        self.reconfigure(LiteSVM::with_precompiles)
    }

    /// Creates the wrapped SOL mint of each token program loaded in this
    /// instance.
    #[napi]
    pub fn with_native_mints(&self) -> Result<()> {
        let mut svm = self.lock_svm()?;
        add_native_mints(&mut svm)
    }
}
