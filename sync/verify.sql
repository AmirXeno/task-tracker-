-- Run as project admin in the SQL Editor AFTER creating a confirmed test user.
-- Uses that user's ID without displaying it. Leaves no rows behind.
begin;
do $$
begin
  if not exists (select 1 from auth.users where email_confirmed_at is not null) then
    raise exception 'Create a confirmed test user first';
  end if;
  if exists (select 1 from public.questhud_vault) then
    raise exception 'Use an empty test project';
  end if;
  if has_table_privilege('anon','public.questhud_vault','SELECT')
    or has_table_privilege('anon','public.questhud_vault','INSERT')
    or has_table_privilege('anon','public.questhud_vault','UPDATE')
    or has_table_privilege('anon','public.questhud_vault','DELETE')
    or has_table_privilege('authenticated','public.questhud_vault','DELETE') then
    raise exception 'Unexpected table privileges';
  end if;
  perform set_config('request.jwt.claims',json_build_object('sub',
    (select id from auth.users where email_confirmed_at is not null limit 1),
    'role','authenticated')::text,true);
end $$;
set local role authenticated;
insert into public.questhud_vault(version,ciphertext) values (1,'temporary-probe');
do $$
begin
  update public.questhud_vault set version=2 where version=1;
  if not found then raise exception 'Owner update failed'; end if;
  update public.questhud_vault set version=3 where version=1;
  if found then raise exception 'Stale update permitted'; end if;
  perform set_config('request.jwt.claims',json_build_object('sub',gen_random_uuid(),'role','authenticated')::text,true);
  if exists (select 1 from public.questhud_vault) then raise exception 'Cross-account read permitted'; end if;
  update public.questhud_vault set version=4;
  if found then raise exception 'Cross-account write permitted'; end if;
end $$;
rollback;
select 'Passed. Probe rolled back.' as result;
