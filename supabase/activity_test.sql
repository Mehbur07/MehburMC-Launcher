-- MehburMC Launcher — activity.sql denetimi (K116). activity.sql'den sonra
-- Supabase → SQL Editor'de çalıştır. Geçici kullanıcılar oluşturur, onların
-- yerine geçer ve hiçbir şey kaydedilmesin diye her zaman hatayla biter:
--   "ACTIVITY_OK ..."  → bütün denetimler geçti
--   "FAIL: ..."        → bir kural bozuk (iletiyi geliştiriciye gönder)

do $test$
declare
  sfx text := substr(md5(random()::text), 1, 4);
  a uuid := gen_random_uuid();  -- oynayan
  b uuid := gen_random_uuid();  -- arkadaşı
  c uuid := gen_random_uuid();  -- yabancı
  d uuid := gen_random_uuid();  -- isteği bekleyen
  e uuid := gen_random_uuid();  -- profili yok (arkadaşlar kapalı)
  who uuid;
  bad text;
  good text;
  r record;
  n int;
begin
  if to_regprocedure('public.friend_activities()') is null then
    raise exception 'FAIL: run activity.sql first (friend_activities is missing)';
  end if;

  -- ---------------------------------------------------------------- hazırlık (postgres olarak)
  insert into auth.users (id, email, aud, role, is_anonymous, created_at, updated_at)
  select x, 'act' || left(x::text, 8) || '@test.invalid', 'authenticated', 'authenticated', false, now(), now()
    from unnest(array[a, b, c, d, e]) x;
  insert into profiles (id, friend_code, display_name, last_seen) values
    (a, 'ACTA-' || upper(sfx), 'Alice', now()), (b, 'ACTB-' || upper(sfx), 'Bob', now()),
    (c, 'ACTC-' || upper(sfx), 'Cem', now()), (d, 'ACTD-' || upper(sfx), 'Deniz', now());
  insert into friendships (requester, addressee, status) values
    (a, b, 'accepted'), (d, a, 'pending');

  -- ---------------------------------------------------------------- Alice oynuyor
  perform set_config('request.jwt.claims',
    json_build_object('sub', a, 'role', 'authenticated', 'is_anonymous', false)::text, true);
  execute 'set local role authenticated';
  perform public.set_activity('1.21.1', 'fabric', 'play.example.org:25570');
  begin
    select count(*) into n from activities;
    raise exception 'FAIL: activities table readable';
  exception when insufficient_privilege then null;
  end;
  begin
    insert into activities (user_id, mc_version, loader) values (b, '1.21.1', 'fabric');
    raise exception 'FAIL: activities table writable';
  exception when insufficient_privilege then null;
  end;
  foreach bad in array array['', 'a b', '-x.org', 'x.org/yol', 'x.org:123456', E'x.org\ny', 'X.ORG', '[::1', repeat('a', 300)] loop
    begin
      perform public.set_activity('1.21.1', 'fabric', bad);
      raise exception 'FAIL: accepted server "%"', bad;
    exception when check_violation then null;
    end;
  end loop;
  -- Yalnız ev ağında çalışan adresler: launcher göndermez, SQL de almaz.
  foreach bad in array array['localhost', 'my-pc', 'my-pc.local', 'nas.lan', 'nas.lan:25570', 'box.home.arpa', 'x.org.',
                             '127.0.0.1', '127.1', '2130706433', '0x7f000001', 'a.0x7f', '010.0.0.1', '1.2.3.256',
                             '10.0.0.4:25565', '172.16.0.1', '172.31.255.255', '192.168.1.20:25570', '169.254.3.4',
                             '100.64.0.1', '100.127.1.1', '192.0.0.1', '192.0.2.1', '198.18.0.1', '198.19.0.1',
                             '198.51.100.1', '203.0.113.1', '0.0.0.0', '224.0.0.1', '255.255.255.255',
                             '[::1]:25565', '[::]', '[fe80::1]', '[fd00::5]', '[ff02::1]', '[::ffff:192.168.1.5]',
                             '[2001:db8::1]', '[2001:0:1::1]', '[2002:c0a8:101::1]', '[8.8.8.8]', '[1:2]'] loop
    begin
      perform public.set_activity('1.21.1', 'fabric', bad);
      raise exception 'FAIL: accepted local server "%"', bad;
    exception when check_violation then null;
    end;
  end loop;
  foreach good in array array['mc.hypixel.net', 'my-pc.local.example.org', 'lan.example.org:25570', '8.8.8.8:25565',
                              '172.15.0.1', '172.32.0.1', '100.63.0.1', '100.128.0.1', '192.0.1.1', '198.20.0.1',
                              '223.255.255.1', '[2606:4700::1111]:25570', '[2001:1::1]'] loop
    begin
      perform public.set_activity('1.21.1', 'fabric', good);
    exception when check_violation then raise exception 'FAIL: rejected public server "%"', good;
    end;
  end loop;
  perform public.set_activity('1.21.1', 'fabric', 'play.example.org:25570');
  begin
    perform public.set_activity('<b>1.21', 'fabric');
    raise exception 'FAIL: accepted a bad version';
  exception when check_violation then null;
  end;
  begin
    perform public.set_activity('1.21.1', 'virus');
    raise exception 'FAIL: accepted a bad loader';
  exception when check_violation then null;
  end;
  select count(*) into n from public.friend_activities();
  if n <> 0 then raise exception 'FAIL: Alice sees % rows, expected none', n; end if;
  execute 'reset role';

  -- Bob (arkadaş) görür; Cem (yabancı) ve Deniz (bekleyen istek) görmez.
  foreach who in array array[b, c, d] loop
    perform set_config('request.jwt.claims',
      json_build_object('sub', who, 'role', 'authenticated', 'is_anonymous', false)::text, true);
    execute 'set local role authenticated';
    select count(*) into n from public.friend_activities();
    if n <> (who = b)::int then raise exception 'FAIL: % rows for %', n, case who when b then 'Bob' when c then 'Cem' else 'Deniz' end; end if;
    execute 'reset role';
  end loop;

  perform set_config('request.jwt.claims',
    json_build_object('sub', b, 'role', 'authenticated', 'is_anonymous', false)::text, true);
  select * into r from public.friend_activities();
  if r.friend <> a or r.mc_version <> '1.21.1' or r.loader <> 'fabric' or r.server <> 'play.example.org:25570' then
    raise exception 'FAIL: Bob got %', r;
  end if;

  -- ---------------------------------------------------------------- süre, çevrimdışı, yasak, engel
  update activities set updated_at = now() - interval '91 seconds' where user_id = a;
  if exists (select 1 from public.friend_activities()) then raise exception 'FAIL: stale activity visible'; end if;
  update activities set updated_at = now() where user_id = a;
  if not exists (select 1 from public.friend_activities()) then raise exception 'FAIL: fresh activity hidden'; end if;

  update profiles set last_seen = null where id = a;
  if exists (select 1 from public.friend_activities()) then raise exception 'FAIL: offline friend visible'; end if;
  update profiles set last_seen = now() where id = a;

  update friendships set status = 'blocked', blocked_by = a where requester = a and addressee = b;
  if exists (select 1 from public.friend_activities()) then raise exception 'FAIL: blocked friend sees the activity'; end if;
  update friendships set status = 'accepted', blocked_by = null where requester = a and addressee = b;

  insert into bans (user_id, reason) values (a, 'test');
  if exists (select 1 from public.friend_activities()) then raise exception 'FAIL: banned friend visible'; end if;
  perform set_config('request.jwt.claims',
    json_build_object('sub', a, 'role', 'authenticated', 'is_anonymous', false)::text, true);
  perform public.set_activity('1.21.1', 'fabric');
  if exists (select 1 from activities where user_id = a) then raise exception 'FAIL: banned user stored'; end if;
  delete from bans where user_id = a;

  -- ---------------------------------------------------------------- sunucusuz, silme, profilsiz, temizlik
  perform public.set_activity('26.3', 'vanilla', 'x.example.org');
  perform public.set_activity('26.3', 'vanilla');
  if (select server from activities where user_id = a) is not null then raise exception 'FAIL: server kept'; end if;
  perform public.set_activity('26.3', 'vanilla', '[2606:4700::1111]:25570');
  perform public.clear_activity();
  if exists (select 1 from activities where user_id = a) then raise exception 'FAIL: clear_activity kept the row'; end if;

  perform public.set_activity('26.3', 'vanilla');
  update activities set updated_at = now() - interval '11 minutes' where user_id = a;
  perform set_config('request.jwt.claims',
    json_build_object('sub', e, 'role', 'authenticated', 'is_anonymous', false)::text, true);
  perform public.set_activity('26.3', 'vanilla');
  if exists (select 1 from activities where user_id = e) then raise exception 'FAIL: stored without a profile'; end if;
  if exists (select 1 from activities where user_id = a) then raise exception 'FAIL: old row not cleaned up'; end if;

  -- Profil silinince (arkadaşlar kapatılınca) kayıt da gider.
  insert into activities (user_id, mc_version, loader) values (b, '26.3', 'vanilla');
  delete from profiles where id = b;
  if exists (select 1 from activities where user_id = b) then raise exception 'FAIL: row outlived the profile'; end if;

  -- Giriş yapmamış ziyaretçi hiçbirini çağıramaz.
  foreach bad in array array['select public.set_activity(''1.21'', ''fabric'')',
                             'select public.clear_activity()', 'select public.friend_activities()'] loop
    begin
      execute 'set local role anon';
      execute bad;
      raise exception 'FAIL: anon can run %', bad;
    exception when insufficient_privilege then null;
    end;
    execute 'reset role';
  end loop;

  raise exception 'ACTIVITY_OK all checks passed (nothing was saved)';
end;
$test$;
