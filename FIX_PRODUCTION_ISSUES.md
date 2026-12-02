# Fix Production Issues - ProofNews

## Issues Identified from Error Logs

| Error | Endpoint | Root Cause |
|-------|----------|------------|
| **500** | `/api/auth/login` | `auth_lockouts` table missing in production Supabase |
| **401** | `/api/analyses` | Login fails → no valid token; CORS misconfiguration |
| **422** | `supabase.co/auth/v1/signup` | Supabase validation (user exists / password policy) |
| **404** | Various | Missing routes or CORS blocking |

---

## Code Changes Made

### 1. API: Resilient Lockout Handling (`apps/api/src/modules/auth/login.ts`)
- Added graceful handling for missing `auth_lockouts` table (error code `PGRST116`)
- Login now works even if migration not applied
- Lockout tracking simply disabled until table exists

### 2. API: CORS Configuration (`apps/api/src/server.ts`)
- Added support for `RENDER_EXTERNAL_URL` environment variable
- Automatically allows the Render deployment URL in CORS

---

## Required Production Actions

### 1. Apply Missing Migration in Supabase Dashboard

Go to **Supabase Dashboard → SQL Editor** and run:

```sql
-- Create auth_lockouts table
create table if not exists public.auth_lockouts (
  email_norm text primary key,
  echecs integer not null default 0,
  verrou_jusqu_a timestamptz
);

alter table public.auth_lockouts enable row level security;

-- Grant service_role access (required by API)
grant all on public.auth_lockouts to service_role;
```

### 2. Set Environment Variables in Render Dashboard

#### proofnews-api Service
| Variable | Value | Source |
|----------|-------|--------|
| `FRONTEND_URL` | `https://dev3packhackthon.onrender.com` | Your actual frontend URL |
| `SUPABASE_URL` | `https://ajvqbvnptwxphajjmjsw.supabase.co` | From `.env` |
| `SUPABASE_SERVICE_ROLE` | `eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...` | From `.env` |
| `SUPABASE_ANON_KEY` | `sb_publishable_aZma48aG3yftfZqwn0U1sw_8gBzpCmA` | From `.env` |

#### proofnews-web Service
| Variable | Value | Source |
|----------|-------|--------|
| `VITE_API_URL` | `https://dev3packhackthon.onrender.com` | Your API URL |
| `VITE_SUPABASE_URL` | `https://ajvqbvnptwxphajjmjsw.supabase.co` | From `.env` |
| `VITE_SUPABASE_ANON_KEY` | `sb_publishable_aZma48aG3yftfZqwn0U1sw_8gBzpCmA` | From `.env` |

### 3. Verify Supabase Auth Settings

In **Supabase Dashboard → Authentication → Settings**:

1. **Site URL**: Set to `https://dev3packhackthon.onrender.com`
2. **Redirect URLs**: Add `https://dev3packhackthon.onrender.com/**`
3. **Email Confirmations**: Check if enabled (causes 422 if user tries to sign up with existing email)
4. **Password Requirements**: Minimum 10 characters (enforced in frontend)

---

## Testing Checklist

After applying fixes:

- [ ] Login works: `POST /api/auth/login` returns 200 with tokens
- [ ] Signup works: `POST /auth/v1/signup` returns 200 (or proper error)
- [ ] Authenticated requests work: `GET /api/analyses` with Bearer token returns 200
- [ ] CORS works: Frontend can call API from production URL
- [ ] Health check: `GET /health` returns 200

---

## Debugging Commands

```bash
# Test API health
curl https://dev3packhackthon.onrender.com/health

# Test login (replace with real credentials)
curl -X POST https://dev3packhackthon.onrender.com/api/auth/login \
  -H "Content-Type: application/json" \
  -d '{"email":"test@example.com","password":"password123"}'

# Test authenticated endpoint (replace with real token)
curl -H "Authorization: Bearer YOUR_TOKEN" \
  https://dev3packhackthon.onrender.com/api/analyses
```

---

## Files Modified

- `apps/api/src/modules/auth/login.ts` - Resilient lockout handling
- `apps/api/src/server.ts` - CORS with RENDER_EXTERNAL_URL support
- `FIX_PRODUCTION_ISSUES.md` - This document