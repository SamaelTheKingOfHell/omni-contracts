use anchor_lang::prelude::*;

#[error_code]
pub enum LaunchError {
    #[msg("The once-only quote fee route is missing or invalid")]
    FeeRouting,
    #[msg("The prospective fee policy or its governance phase is invalid")]
    FeePolicy,
    #[msg("The instruction is not permitted in this launch phase")]
    Phase,
    #[msg("The tracked reserve has not reached the required net graduation backing")]
    GraduationBacking,
    #[msg("The launch configuration cannot protect the original supply and migration inventory")]
    Configuration,
    #[msg("Only distinct classic six-decimal token mints are supported")]
    Mint,
    #[msg("The launch quote calculation rejected this amount or state")]
    Quote,
    #[msg("The signed swap deadline has passed")]
    Expired,
    #[msg("The signed minimum output was not satisfied")]
    Slippage,
    #[msg("Checked launch accounting overflowed")]
    Arithmetic,
    #[msg("Tracked capital or token inventory is not fully backed")]
    Insolvent,
    #[msg("The recipient is invalid or aliases a protected vault")]
    Recipient,
    #[msg("The community category, partition or publication terms are invalid")]
    CommunityTerms,
    #[msg("The immutable category budget or reserve snapshot does not cover this award")]
    CommunityBudget,
    #[msg("Actual independent governance approvals are required")]
    CommunityApproval,
    #[msg("The distribution is outside its permitted approval or activation phase")]
    CommunityWindow,
    #[msg("The complete owner-bound award and sum proof do not match this publication")]
    CommunityProof,
    #[msg("The token metadata must be canonical, immutable and content addressed")]
    Metadata,
    #[msg("The isolated GPU reserve custody or once-only migration state is invalid")]
    GpuCustody,
    #[msg("The future GPU target must match the approved immutable program and canonical destination")]
    GpuTarget,
    #[msg("Community and GPU payouts open only after graduation")]
    FundingOnly,
    #[msg("New buys are stopped for a limited time; sells stay open")]
    BuyStopped,
    #[msg("The buy is larger than the per-buy limit")]
    BuyTooLarge,
    #[msg("The wallet reached its opening-window buy limit")]
    WalletWindowCap,
    #[msg("During the opening window a wallet can sell only some minutes after its last buy")]
    SellTooSoon,
    #[msg("One curve or pool buy per transaction, called directly")]
    OneBuyPerTransaction,
    #[msg("A minimum output above zero is required")]
    MinimumRequired,
    #[msg("Two distinct reserve governors must sign, and the stop can be used once")]
    BuyStop,
    #[msg("Original distinct governor approvals are required for GPU activation")]
    GpuApproval,
    #[msg("The GPU proposal is outside its fixed notice, execution or replay window")]
    GpuWindow,
    #[msg("A forced graduation needs 90 days or half the sale sold, then its notice, and runs once")]
    ForceGraduation,
}
