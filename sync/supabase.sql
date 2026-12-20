-- Apply once to a dedicated free project, after creating the account.
create table public.questhud_vault (
 owner uuid primary key default auth.uid() references auth.users(id) on delete cascade,
 version bigint not null check (version > 0),
 ciphertext text not null check (octet_length(ciphertext) <= 8388608)
);
alter table public.questhud_vault enable row level security;
revoke all on public.questhud_vault from anon, authenticated;
grant select,insert,update on public.questhud_vault to authenticated;
create policy own_vault on public.questhud_vault for all to authenticated
 using (owner=(select auth.uid())) with check (owner=(select auth.uid()));
