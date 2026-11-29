alter table public.chain_txs alter column chain_id drop not null;
comment on column public.chain_txs.chain_id is 'EVM uniquement ; null pour Solana';
comment on column public.chain_txs.bloc is 'Numéro de bloc (EVM) ou slot (Solana)';
