import fs from 'node:fs';
import path from 'node:path';

// Configure Capacitor Android project for Android 13 (API 33) + Snapdragon 870 / 120Hz AMOLED / 12GB RAM

// 1. Ensure minSdk 24, targetSdk 33 (Android 13 native) & compileSdk 34
const varsPath = 'android/variables.gradle';
if (fs.existsSync(varsPath)) {
  let v = fs.readFileSync(varsPath, 'utf8');
  v = v.replace(/minSdkVersion\s*=\s*\d+/, 'minSdkVersion = 24');
  v = v.replace(/targetSdkVersion\s*=\s*\d+/, 'targetSdkVersion = 33');
  v = v.replace(/compileSdkVersion\s*=\s*\d+/, 'compileSdkVersion = 34');
  fs.writeFileSync(varsPath, v);
  console.log('Updated android/variables.gradle (minSdk=24, targetSdk=33, compileSdk=34).');
}

// 2. Sync versionCode & versionName from package.json into android/app/build.gradle
const pkg = JSON.parse(fs.readFileSync('package.json', 'utf8'));
const appGradlePath = 'android/app/build.gradle';
if (fs.existsSync(appGradlePath)) {
  let g = fs.readFileSync(appGradlePath, 'utf8');
  const parts = String(pkg.version || '1.3.0').split('.').map((n) => parseInt(n, 10) || 0);
  const versionCode = parts[0] * 10000 + parts[1] * 100 + parts[2];
  g = g.replace(/versionCode\s+\d+/, `versionCode ${versionCode}`);
  g = g.replace(/versionName\s+"[^"]+"/, `versionName "${pkg.version}"`);
  fs.writeFileSync(appGradlePath, g);
  console.log(`Updated android/app/build.gradle (versionCode=${versionCode}, versionName=${pkg.version}).`);
}

// 3. Configure Android 13 Game Mode, 12GB RAM largeHeap, hardware acceleration, Predictive Back & VIBRATE
const manifestPath = 'android/app/src/main/AndroidManifest.xml';
if (fs.existsSync(manifestPath)) {
  let m = fs.readFileSync(manifestPath, 'utf8');
  const appAttrs = [
    ['android:hardwareAccelerated', 'android:hardwareAccelerated="true"'],
    ['android:largeHeap', 'android:largeHeap="true"'],
    ['android:appCategory', 'android:appCategory="game"'],
    ['android:enableOnBackInvokedCallback', 'android:enableOnBackInvokedCallback="true"'],
  ];
  for (const [key, attr] of appAttrs) {
    if (!m.includes(key)) {
      m = m.replace(/<application\b/, `<application\n        ${attr}`);
    }
  }
  if (!m.includes('android.permission.VIBRATE')) {
    m = m.replace(
      /<uses-permission android:name="android\.permission\.INTERNET"\s*\/>/,
      '<uses-permission android:name="android.permission.INTERNET" />\n    <uses-permission android:name="android.permission.VIBRATE" />'
    );
  }
  // Add deep-link intent-filter for native Lichess OAuth2 PKCE callback (chivalrychess://oauth)
  if (!m.includes('android:scheme="chivalrychess"')) {
    const oauthIntent = `
            <intent-filter>
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.DEFAULT" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="chivalrychess" android:host="oauth" />
            </intent-filter>
        </activity>`;
    m = m.replace(/<\/activity>/, oauthIntent);
  }
  fs.writeFileSync(manifestPath, m);
  console.log('Updated AndroidManifest.xml with Android 13 Game Mode, largeHeap, Predictive Back, OAuth deep-link, and VIBRATE.');
}

// 4. Write True 120Hz Android 13 Immersive MainActivity.java
const mainActPath = 'android/app/src/main/java/com/chivalrychess/chess/MainActivity.java';
fs.mkdirSync(path.dirname(mainActPath), { recursive: true });

const mainActJava = `package com.chivalrychess.chess;

import android.app.GameManager;
import android.app.GameState;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.PixelFormat;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.Display;
import android.view.Gravity;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.webkit.JavascriptInterface;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.widget.FrameLayout;
import android.widget.Toast;
import androidx.activity.OnBackPressedCallback;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;
import com.getcapacitor.BridgeActivity;
import org.json.JSONObject;

public class MainActivity extends BridgeActivity {
    private long lastBackPressMs = 0L;
    private String pendingOAuthUrl = null;
    private float targetRefreshRate = 120.0f;
    private float currentDisplayHz = 60.0f;
    private SurfaceView refreshVoterView = null;
    private Surface voterSurface = null;

    private class ChivalryChessNativeBridge {
        @JavascriptInterface
        public void openExternalUrl(String url) {
            runOnUiThread(() -> {
                try {
                    Intent browserIntent = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                    browserIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    startActivity(browserIntent);
                } catch (Exception ignored) {
                }
            });
        }

        @JavascriptInterface
        public int getDisplayHz() {
            return Math.max(60, Math.round(currentDisplayHz));
        }
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        enableFlagshipDisplayMode();
        registerAndroid13BackHandler();
        captureOAuthIntent(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        captureOAuthIntent(intent);
        deliverPendingOAuth();
    }

    @Override
    public void onAttachedToWindow() {
        super.onAttachedToWindow();
        requestHighestRefreshRate();
        applyImmersiveSystemBars();
    }

    @Override
    public void onStart() {
        super.onStart();
        tuneWebViewFor120Hz();
    }

    @Override
    public void onResume() {
        super.onResume();
        requestHighestRefreshRate();
        signalAndroid13GameMode();
        applyImmersiveSystemBars();
        deliverPendingOAuth();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            requestHighestRefreshRate();
            signalAndroid13GameMode();
            applyImmersiveSystemBars();
        }
    }

    private void tuneWebViewFor120Hz() {
        if (this.bridge != null && this.bridge.getWebView() != null) {
            WebView wv = this.bridge.getWebView();
            wv.addJavascriptInterface(new ChivalryChessNativeBridge(), "ChivalryChessNative");
            // Keep LAYER_TYPE_NONE on a FLAG_HARDWARE_ACCELERATED window so HWUI skips
            // allocating a redundant 2560x1600 offscreen FBO copy every frame!
            wv.setLayerType(View.LAYER_TYPE_NONE, null);
            wv.setOverScrollMode(View.OVER_SCROLL_NEVER);
            wv.setVerticalScrollBarEnabled(false);
            wv.setHorizontalScrollBarEnabled(false);
            wv.setBackgroundColor(0xFF0A0D14);
            WebSettings settings = wv.getSettings();
            settings.setMediaPlaybackRequiresUserGesture(false);
            settings.setDomStorageEnabled(true);
            settings.setDatabaseEnabled(true);
            settings.setCacheMode(WebSettings.LOAD_DEFAULT);
            attachHighRefreshVoter();
            signalAndroid13GameMode();
            deliverPendingOAuth();
        }
    }

    // Cast an explicit Android 11-13 SurfaceFlinger frame-rate vote via a 1x1 transparent SurfaceView
    // so SurfaceFlinger & ZUI / HyperOS / OneUI prioritize the panel's peak 120Hz mode!
    private void attachHighRefreshVoter() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R || refreshVoterView != null) return;
        ViewGroup content = findViewById(android.R.id.content);
        if (content == null) return;
        try {
            SurfaceView sv = new SurfaceView(this);
            sv.setZOrderOnTop(false);
            sv.setFocusable(false);
            sv.setClickable(false);
            sv.getHolder().setFormat(PixelFormat.TRANSPARENT);
            sv.getHolder().addCallback(new SurfaceHolder.Callback() {
                @Override
                public void surfaceCreated(SurfaceHolder holder) {
                    voterSurface = holder.getSurface();
                    voteSurfaceRefreshRate(voterSurface);
                }

                @Override
                public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
                    voterSurface = holder.getSurface();
                    voteSurfaceRefreshRate(voterSurface);
                }

                @Override
                public void surfaceDestroyed(SurfaceHolder holder) {
                    voterSurface = null;
                }
            });
            FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(1, 1, Gravity.TOP | Gravity.START);
            content.addView(sv, 0, params);
            refreshVoterView = sv;
        } catch (Exception ignored) {
        }
    }

    private void voteSurfaceRefreshRate(Surface surface) {
        if (surface == null || !surface.isValid()) return;
        float hz = Math.max(60.0f, targetRefreshRate);
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                surface.setFrameRate(
                    hz,
                    Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE,
                    Surface.CHANGE_FRAME_RATE_ALWAYS
                );
            } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                surface.setFrameRate(hz, Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE);
            }
        } catch (Exception ignored) {
        }
    }

    private void signalAndroid13GameMode() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            try {
                GameManager gm = getSystemService(GameManager.class);
                if (gm != null) {
                    gm.setGameState(new GameState(false, GameState.MODE_GAMEPLAY_UNINTERRUPTIBLE));
                }
            } catch (Exception ignored) {
            }
        }
    }

    private void captureOAuthIntent(Intent intent) {
        if (intent == null) return;
        Uri data = intent.getData();
        if (data != null && "chivalrychess".equals(data.getScheme()) && "oauth".equals(data.getHost())) {
            pendingOAuthUrl = data.toString();
        }
    }

    private void deliverPendingOAuth() {
        if (pendingOAuthUrl == null || this.bridge == null || this.bridge.getWebView() == null) return;
        final String urlToSend = pendingOAuthUrl;
        pendingOAuthUrl = null;
        WebView wv = this.bridge.getWebView();
        wv.postDelayed(() -> wv.evaluateJavascript(
            "(function(){ if(typeof window.__chivalryChessOAuthCallback==='function'){ window.__chivalryChessOAuthCallback(" + JSONObject.quote(urlToSend) + "); } })()",
            null
        ), 280);
    }

    private void enableFlagshipDisplayMode() {
        Window window = getWindow();
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        window.addFlags(WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED);
        window.setStatusBarColor(Color.TRANSPARENT);
        window.setNavigationBarColor(Color.TRANSPARENT);
        WindowCompat.setDecorFitsSystemWindows(window, false);

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            WindowManager.LayoutParams lp = window.getAttributes();
            lp.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            window.setAttributes(lp);
        }

        requestHighestRefreshRate();
        applyImmersiveSystemBars();
    }

    // Request BOTH preferredDisplayModeId AND preferredRefreshRate so MIUI/HyperOS/ColorOS/OneUI
    // Snapdragon 870 Android 13 ROMs hold a locked 120Hz panel refresh rate for WebView!
    private void requestHighestRefreshRate() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Display display = getDisplay();
            if (display != null) {
                Display.Mode current = display.getMode();
                currentDisplayHz = current.getRefreshRate();
                Display.Mode best = current;
                for (Display.Mode mode : display.getSupportedModes()) {
                    if (mode.getPhysicalWidth() == current.getPhysicalWidth()
                        && mode.getPhysicalHeight() == current.getPhysicalHeight()
                        && mode.getRefreshRate() > best.getRefreshRate()) {
                        best = mode;
                    }
                }
                targetRefreshRate = best.getRefreshRate();
                WindowManager.LayoutParams lp = getWindow().getAttributes();
                boolean changed = false;
                if (lp.preferredDisplayModeId != best.getModeId()) {
                    lp.preferredDisplayModeId = best.getModeId();
                    changed = true;
                }
                if (lp.preferredRefreshRate != best.getRefreshRate()) {
                    lp.preferredRefreshRate = best.getRefreshRate();
                    changed = true;
                }
                if (changed) {
                    getWindow().setAttributes(lp);
                }
                voteSurfaceRefreshRate(voterSurface);
            }
        }
    }

    private void applyImmersiveSystemBars() {
        WindowInsetsControllerCompat controller =
            WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
        if (controller != null) {
            controller.setAppearanceLightStatusBars(false);
            controller.setAppearanceLightNavigationBars(false);
            controller.setSystemBarsBehavior(
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            );
            controller.hide(WindowInsetsCompat.Type.systemBars());
        }
    }

    // Android 13 Predictive Back: close modals/drawers cleanly first, then require double-back to exit!
    private void registerAndroid13BackHandler() {
        getOnBackPressedDispatcher().addCallback(this, new OnBackPressedCallback(true) {
            @Override
            public void handleOnBackPressed() {
                WebView wv = (bridge != null) ? bridge.getWebView() : null;
                if (wv == null) {
                    confirmExit();
                    return;
                }
                wv.evaluateJavascript(
                    "(function(){ return typeof window.__chivalryChessHandleBack === 'function' ? !!window.__chivalryChessHandleBack() : false; })()",
                    value -> {
                        if ("true".equals(value)) {
                            return;
                        }
                        confirmExit();
                    }
                );
            }
        });
    }

    private void confirmExit() {
        long now = System.currentTimeMillis();
        if (now - lastBackPressMs < 2000L) {
            finish();
        } else {
            lastBackPressMs = now;
            Toast.makeText(this, "Swipe back again to exit Chivalry Chess", Toast.LENGTH_SHORT).show();
        }
    }
}
`;

fs.writeFileSync(mainActPath, mainActJava, 'utf8');
console.log('Wrote True 120Hz Android 13 Immersive MainActivity.java.');

// 5. Install Custom ChivalryChess Launcher Icons & Android 8-15 Adaptive Icon XML across all densities!
const resDir = 'android/app/src/main/res';
const densityMap = [
  ['mipmap-mdpi', 'icons/android-mdpi.png'],
  ['mipmap-hdpi', 'icons/android-hdpi.png'],
  ['mipmap-xhdpi', 'icons/android-xhdpi.png'],
  ['mipmap-xxhdpi', 'icons/android-xxhdpi.png'],
  ['mipmap-xxxhdpi', 'icons/android-xxxhdpi.png'],
];
let installedIcons = 0;
for (const [dirName, srcFile] of densityMap) {
  if (!fs.existsSync(srcFile)) continue;
  const targetDir = path.join(resDir, dirName);
  fs.mkdirSync(targetDir, { recursive: true });
  fs.copyFileSync(srcFile, path.join(targetDir, 'ic_launcher.png'));
  fs.copyFileSync(srcFile, path.join(targetDir, 'ic_launcher_round.png'));
  installedIcons++;
}
if (fs.existsSync('icons/android-fg-432.png')) {
  const fgDir = path.join(resDir, 'drawable-nodpi');
  fs.mkdirSync(fgDir, { recursive: true });
  fs.copyFileSync('icons/android-fg-432.png', path.join(fgDir, 'ic_launcher_chivalrychess_fg.png'));

  const valuesDir = path.join(resDir, 'values');
  fs.mkdirSync(valuesDir, { recursive: true });
  const stringsPath = path.join(valuesDir, 'strings.xml');
  if (fs.existsSync(stringsPath)) {
    let sx = fs.readFileSync(stringsPath, 'utf8');
    sx = sx.replace(/<string name="app_name">[^<]*<\/string>/, '<string name="app_name">Chivalry Chess</string>');
    sx = sx.replace(/<string name="title_activity_main">[^<]*<\/string>/, '<string name="title_activity_main">Chivalry Chess</string>');
    fs.writeFileSync(stringsPath, sx, 'utf8');
    console.log('Synced Android launcher name to Chivalry Chess in strings.xml.');
  }
  fs.writeFileSync(
    path.join(valuesDir, 'ic_launcher_background.xml'),
    `<?xml version="1.0" encoding="utf-8"?>\n<resources>\n    <color name="ic_launcher_background">#090C14</color>\n</resources>\n`,
    'utf8'
  );

  const anydpiDir = path.join(resDir, 'mipmap-anydpi-v26');
  fs.mkdirSync(anydpiDir, { recursive: true });
  const adaptiveXml = `<?xml version="1.0" encoding="utf-8"?>\n<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n    <background android:drawable="@color/ic_launcher_background" />\n    <foreground android:drawable="@drawable/ic_launcher_chivalrychess_fg" />\n</adaptive-icon>\n`;
  fs.writeFileSync(path.join(anydpiDir, 'ic_launcher.xml'), adaptiveXml, 'utf8');
  fs.writeFileSync(path.join(anydpiDir, 'ic_launcher_round.xml'), adaptiveXml, 'utf8');
  console.log(`Installed custom ChivalryChess Adaptive Launcher Icons across ${installedIcons} densities + nodpi foreground.`);
}
