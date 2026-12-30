-- MehburMC Launcher — K116: arkadaş ne oynuyor.
-- Supabase → SQL Editor'de phase24.sql'den sonra çalıştır, ardından
-- activity_test.sql. Birden fazla çalıştırmak güvenlidir.
--
-- Oyun açıkken launcher 45 sn'de bir set_activity() çağırır, oyun kapanınca
-- clear_activity(). Yalnız son durum tutulur (kişi başına tek satır, geçmiş
-- yok). 90 sn'dir yenilenmeyen kayıt ve çevrimdışı kişi görünmez. Tabloya
-- doğrudan erişim yoktur; yalnız aşağıdaki fonksiyonlar okur ve yazar.

-- Arkadaşların da bağlanabileceği adres mi? "ad[:port]", "1.2.3.4[:port]" ya da
-- "[ipv6][:port]". Yalnız ev ağında çalışan adresler ve bunların değişik
-- yazımları (127.1, 0x7f000001) reddedilir; launcher'daki public_address ile aynı.
create or replace function public.is_public_server(p_server text)
returns boolean language plpgsql immutable strict set search_path = '' as $$
declare
  host text := regexp_replace(p_server, ':[0-9]{1,5}$', '');
  last text := substring(host from '[^.]*$');
begin
  if p_server !~ '^([0-9a-z_][0-9a-z_.-]{0,252}|\[[0-9a-f:.]{2,45}\])(:[0-9]{1,5})?$' then
    return false;
  end if;
  if left(host, 1) = '[' then
    -- Yalnız genel IPv6; içine yerel IPv4 saklayabilen 6to4 ve Teredo hariç.
    -- IPv4 bu aralıkta olamaz, bu yüzden köşeli parantezde o da reddedilir.
    return btrim(host, '[]')::inet << '2000::/3'
       and not btrim(host, '[]')::inet <<= any (array['2001::/32', '2001:db8::/32', '2002::/16']::inet[]);
  end if;
  if host ~ '^(0|[1-9][0-9]{0,2})(\.(0|[1-9][0-9]{0,2})){3}$' then
    return not host::inet <<= any (array[
      '0.0.0.0/8', '10.0.0.0/8', '100.64.0.0/10', '127.0.0.0/8', '169.254.0.0/16',
      '172.16.0.0/12', '192.0.0.0/24', '192.0.2.0/24', '192.168.0.0/16', '198.18.0.0/15',
      '198.51.100.0/24', '203.0.113.0/24', '224.0.0.0/3']::inet[]);
  end if;
  -- Noktasız ad ev ağındaki bir bilgisayardır; rakamla biten ad bir IP yazımıdır.
  return strpos(host, '.') > 0 and last ~ '^[a-z]'
     and last <> all (array['local', 'localhost', 'localdomain', 'lan', 'home', 'internal',
                            'intranet', 'private', 'corp', 'arpa', 'test', 'invalid']);
exception when invalid_text_representation then
  return false;
end;
$$;

create table if not exists public.activities (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  mc_version text not null
    check (mc_version ~ '^[0-9A-Za-z][0-9A-Za-z ._+-]{0,39}$'),
  loader text not null
    check (loader in ('vanilla', 'fabric', 'quilt', 'legacyFabric', 'forge', 'neoForge', 'optifine')),
  -- Paylaşılmıyorsa null.
  server text check (public.is_public_server(server)),
  updated_at timestamptz not null default now()
);
create index if not exists activities_updated_at on public.activities (updated_at);

alter table public.activities enable row level security;
revoke all on public.activities from anon, authenticated;

create or replace function public.set_activity(
  p_version text, p_loader text, p_server text default null
) returns void language plpgsql security definer set search_path = public as $$
declare me uuid := auth.uid();
begin
  -- Açık kalmış eski kayıtlar (kapanan bilgisayar, kopan internet) temizlenir.
  delete from activities where updated_at < now() - interval '10 minutes';
  if me is null or public.is_banned(me) then
    delete from activities where user_id = me;
    return;
  end if;
  -- Arkadaşlar kapalıysa profil yoktur: hiçbir şey yazılmaz.
  insert into activities as a (user_id, mc_version, loader, server, updated_at)
  select p.id, p_version, p_loader, p_server, now() from profiles p where p.id = me
  on conflict (user_id) do update
    set mc_version = excluded.mc_version, loader = excluded.loader,
        server = excluded.server, updated_at = excluded.updated_at;
end;
$$;

create or replace function public.clear_activity()
returns void language sql security definer set search_path = public as $$
  delete from activities where user_id = auth.uid();
$$;

-- Çağıranın kabul edilmiş ve şu an çevrimiçi arkadaşlarının oyunu.
create or replace function public.friend_activities()
returns table (friend uuid, mc_version text, loader text, server text)
language sql stable security definer set search_path = public as $$
  select a.user_id, a.mc_version, a.loader, a.server
    from friendships f
    join activities a
      on a.user_id = case when f.requester = auth.uid() then f.addressee else f.requester end
    join profiles p on p.id = a.user_id
   where (f.requester = auth.uid() or f.addressee = auth.uid())
     and f.status = 'accepted'
     and a.updated_at > now() - interval '90 seconds'
     -- go_offline() son görülmeyi siler: çıkış yapan kişi hemen gizlenir.
     and p.last_seen > now() - interval '90 seconds'
     and not public.is_banned(a.user_id);
$$;

revoke execute on function public.set_activity(text, text, text), public.clear_activity(),
  public.friend_activities() from public, anon;
revoke execute on function public.is_public_server(text) from public, anon, authenticated;
grant execute on function public.set_activity(text, text, text), public.clear_activity(),
  public.friend_activities() to authenticated;
