# Google OAuth Setup Guide

## 📍 Your Google OAuth Redirect URL

```
http://localhost:8080/api/auth/google/callback
```

For production, replace `localhost:8080` with your actual domain, e.g.:
```
https://yourdomain.com/api/auth/google/callback
```

---

## 🔑 How to Get Google OAuth Credentials

### Step 1: Go to Google Cloud Console
Visit: https://console.cloud.google.com/

### Step 2: Create or Select a Project
- Click the project dropdown at the top
- Click "New Project" or select an existing one
- Name it something like "Homework Explainer"

### Step 3: Enable Google+ API
1. Go to "APIs & Services" → "Library"
2. Search for "Google+ API"
3. Click it and press "Enable"

### Step 4: Create OAuth 2.0 Credentials
1. Go to "APIs & Services" → "Credentials"
2. Click "+ CREATE CREDENTIALS" at the top
3. Select "OAuth client ID"
4. If prompted, configure the OAuth consent screen:
   - User Type: External (unless you have Workspace)
   - App name: Homework Explainer
   - User support email: Your email
   - Developer contact: Your email
   - Scopes: Add these:
     - `openid`
     - `email`
     - `profile`
   - Test users: Add your email (for testing)

5. Back to creating OAuth client ID:
   - Application type: **Web application**
   - Name: Homework Explainer Backend
   
6. **Authorized redirect URIs**: Add these URLs:
   ```
   http://localhost:8080/api/auth/google/callback
   http://127.0.0.1:8080/api/auth/google/callback
   ```
   
   For production, also add:
   ```
   https://yourdomain.com/api/auth/google/callback
   ```

7. Click "Create"

### Step 5: Copy Your Credentials
- You'll see a popup with:
  - **Client ID** (looks like: `123456789-abcdefg.apps.googleusercontent.com`)
  - **Client Secret** (looks like: `GOCSPX-abcd1234...`)
- Save these securely!

---

## 🔧 Backend Configuration

Add these to your `.env` file:

```bash
# Google OAuth Configuration
GOOGLE_CLIENT_ID=your_client_id_here
GOOGLE_CLIENT_SECRET=your_client_secret_here
GOOGLE_REDIRECT_URI=http://localhost:8080/api/auth/google/callback
```

For production:
```bash
GOOGLE_REDIRECT_URI=https://yourdomain.com/api/auth/google/callback
```

---

## 🚀 API Endpoints

### 1. Get Redirect URL (for setup reference)
```bash
GET http://localhost:8080/api/auth/google/redirect-url
```

Response:
```json
{
  "redirect_uri": "http://localhost:8080/api/auth/google/callback",
  "instructions": [
    "1. Go to https://console.cloud.google.com/",
    "2. Create a new project or select existing project",
    ...
  ]
}
```

### 2. Get Google Login URL
```bash
GET http://localhost:8080/api/auth/google/login
```

Response:
```json
{
  "auth_url": "https://accounts.google.com/o/oauth2/v2/auth?client_id=...&redirect_uri=..."
}
```

**Frontend Usage:**
```typescript
// Get the auth URL from backend
const response = await fetch('http://localhost:8080/api/auth/google/login');
const { auth_url } = await response.json();

// Redirect user to Google login
window.location.href = auth_url;
```

### 3. OAuth Callback (Google redirects here)
```
GET http://localhost:8080/api/auth/google/callback?code=xxx&state=xxx
```

This endpoint:
1. Exchanges the authorization code for an access token
2. Fetches user info from Google (email, name, Google ID)
3. Creates or updates the user in your database
4. Redirects back to your frontend with success

**Redirect URL:**
```
http://localhost:3000?auth_success=true&user_id=123
```

Or on error:
```
http://localhost:3000?auth_error=access_denied
```

---

## 🔄 User Migration Strategy

### Current System
- Users identified by `device_fingerprint` (UUID in localStorage)
- Problem: Can't sync across devices

### After OAuth Integration
- Users can sign in with Google
- Database stores both `device_fingerprint` AND `google_id`
- Old users can continue using device fingerprint
- New users use Google OAuth

### Database Schema Changes
```sql
-- New columns added to users table:
google_id VARCHAR(255)       -- Google user ID
email VARCHAR(255)           -- User's email from Google
display_name VARCHAR(255)    -- User's name from Google
updated_at TIMESTAMP         -- Last login/update time

-- Constraint: User must have either device_fingerprint OR google_id
```

### Migration Code Example (Future)
```typescript
// Allow existing device users to link their Google account
async function linkGoogleAccount(deviceFingerprint: string, googleId: string) {
  await db.query(`
    UPDATE users 
    SET google_id = $1, updated_at = NOW()
    WHERE device_fingerprint = $2
  `, [googleId, deviceFingerprint]);
}
```

---

## 🧪 Testing the OAuth Flow

### 1. Start Backend
```bash
cd homework-explainer-backend
cargo run
```

### 2. Test the Redirect URL Endpoint
```bash
curl http://localhost:8080/api/auth/google/redirect-url | jq
```

Should return your redirect URI and instructions.

### 3. Test Login Flow (in browser)
```bash
# Get the auth URL
curl http://localhost:8080/api/auth/google/login | jq -r '.auth_url'
```

Copy the URL and paste it in your browser. You should:
1. See Google's login page
2. After logging in, be redirected to your callback URL
3. Backend will create/update user
4. You'll be redirected to `localhost:3000?auth_success=true&user_id=X`

### 4. Check Database
```sql
SELECT * FROM users WHERE google_id IS NOT NULL;
```

Should show your Google-authenticated user with:
- google_id
- email
- display_name
- created_at
- updated_at

---

## 🛡️ Security Notes

### State Parameter
- The `state` parameter prevents CSRF attacks
- Currently generates a random UUID per request
- **For production:** Store state in Redis/session with expiry
- Validate state matches when callback is received

### Token Storage
- Backend exchanges code for access_token
- Access token is NOT stored (only used to fetch user info)
- Only user info (ID, email, name) is stored in database

### HTTPS Required in Production
- Google OAuth requires HTTPS for production domains
- Localhost is exempt (can use HTTP)
- Use Let's Encrypt for free SSL certificates

---

## 🌐 Frontend Integration Example

```typescript
// Button to trigger Google login
function GoogleLoginButton() {
  const handleGoogleLogin = async () => {
    try {
      const response = await fetch('http://localhost:8080/api/auth/google/login');
      const { auth_url } = await response.json();
      window.location.href = auth_url;
    } catch (error) {
      console.error('Failed to initiate Google login:', error);
    }
  };

  return (
    <button onClick={handleGoogleLogin}>
      Sign in with Google
    </button>
  );
}

// Handle callback on your app's home page
useEffect(() => {
  const params = new URLSearchParams(window.location.search);
  
  if (params.get('auth_success') === 'true') {
    const userId = params.get('user_id');
    console.log('Logged in as user:', userId);
    
    // Clear URL params
    window.history.replaceState({}, '', window.location.pathname);
    
    // Fetch user profile, update UI, etc.
    fetchUserProfile(userId);
  }
  
  if (params.get('auth_error')) {
    console.error('Auth error:', params.get('auth_error'));
    alert('Login failed. Please try again.');
  }
}, []);
```

---

## 📊 Database Queries

### Get user by Google ID
```sql
SELECT * FROM users WHERE google_id = 'google_user_id_here';
```

### Get all OAuth users
```sql
SELECT id, email, display_name, created_at, is_paid 
FROM users 
WHERE google_id IS NOT NULL
ORDER BY created_at DESC;
```

### Link device fingerprint to Google account
```sql
UPDATE users 
SET google_id = 'google_id', 
    email = 'user@example.com', 
    display_name = 'User Name',
    updated_at = NOW()
WHERE device_fingerprint = 'existing_fingerprint';
```

---

## ✅ Checklist

Before going live:

- [ ] Google Cloud Project created
- [ ] Google+ API enabled
- [ ] OAuth consent screen configured
- [ ] OAuth client ID created
- [ ] Redirect URIs configured (localhost + production)
- [ ] Client ID and Secret added to `.env`
- [ ] Backend runs without errors: `cargo run`
- [ ] Redirect URL endpoint works: `/api/auth/google/redirect-url`
- [ ] Login flow tested in browser
- [ ] User created in database after login
- [ ] Frontend updated to use OAuth
- [ ] Production domain configured (HTTPS required)
- [ ] State validation implemented (for production)
- [ ] CORS configured for production domain

---

## 🔗 Useful Links

- [Google Cloud Console](https://console.cloud.google.com/)
- [Google OAuth 2.0 Documentation](https://developers.google.com/identity/protocols/oauth2)
- [OAuth 2.0 Playground](https://developers.google.com/oauthplayground/)
- [OpenID Connect Specification](https://openid.net/connect/)

---

## 🆘 Common Issues

### "redirect_uri_mismatch" error
- Make sure the redirect URI in your code exactly matches the one in Google Console
- Check for trailing slashes, http vs https, localhost vs 127.0.0.1

### "invalid_client" error
- Check your Client ID and Client Secret are correct
- Make sure you copied them completely (no extra spaces)

### "access_denied" error
- User clicked "Cancel" or declined permissions
- Check OAuth consent screen configuration

### User not created in database
- Check backend logs for errors
- Verify database migration ran: `SELECT * FROM information_schema.columns WHERE table_name='users' AND column_name='google_id';`
- Test database connection: `psql $DATABASE_URL`

---

Need help? Check the backend logs: `cargo run` shows detailed error messages.
