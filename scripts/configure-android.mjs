import fs from 'node:fs';
import path from 'node:path';

// Configure Capacitor Android project for Android 13+ and Snapdragon 870 / 120Hz OLED flagship hardware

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
  const parts = String(pkg.version || '1.2.0').split('.').map((n) => parseInt(n, 10) || 0);
  const versionCode = parts[0] * 10000 + parts[1] * 100 + parts[2];
  g = g.replace(/versionCode\s+\d+/, `versionCode ${versionCode}`);
  g = g.replace(/versionName\s+"[^"]+"/, `versionName "${pkg.version}"`);
  fs.writeFileSync(appGradlePath, g);
  console.log(`Updated android/app/build.gradle (versionCode=${versionCode}, versionName=${pkg.version}).`);
}

// 3. Enable hardwareAccelerated, largeHeap (for 12GB RAM headroom), and VIBRATE permission in AndroidManifest.xml
const manifestPath = 'android/app/src/main/AndroidManifest.xml';
if (fs.existsSync(manifestPath)) {
  let m = fs.readFileSync(manifestPath, 'utf8');
  if (!m.includes('android:hardwareAccelerated')) {
    m = m.replace(/<application\b/, '<application\n        android:hardwareAccelerated="true"');
  }
  if (!m.includes('android:largeHeap')) {
    m = m.replace(/<application\b/, '<application\n        android:largeHeap="true"');
  }
  if (!m.includes('android.permission.VIBRATE')) {
    m = m.replace(
      /<uses-permission android:name="android\.permission\.INTERNET"\s*\/>/,
      '<uses-permission android:name="android.permission.INTERNET" />\n    <uses-permission android:name="android.permission.VIBRATE" />'
    );
  }
  fs.writeFileSync(manifestPath, m);
  console.log('Updated AndroidManifest.xml with hardwareAccelerated, largeHeap, and VIBRATE.');
}

// 4. Write Snapdragon 870 / 120Hz Immersive MainActivity.java
const mainActPath = 'android/app/src/main/java/com/crownbreaker/chess/MainActivity.java';
fs.mkdirSync(path.dirname(mainActPath), { recursive: true });

const mainActJava = `package com.crownbreaker.chess;

import android.os.Build;
import android.os.Bundle;
import android.view.Display;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.webkit.WebSettings;
import android.webkit.WebView;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;
import com.getcapacitor.BridgeActivity;

public class MainActivity extends BridgeActivity {
    private boolean refreshRateApplied = false;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        enableFlagshipDisplayMode();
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
        if (this.bridge != null && this.bridge.getWebView() != null) {
            WebView wv = this.bridge.getWebView();
            wv.setLayerType(View.LAYER_TYPE_HARDWARE, null);
            WebSettings settings = wv.getSettings();
            settings.setMediaPlaybackRequiresUserGesture(false);
        }
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            requestHighestRefreshRate();
            applyImmersiveSystemBars();
        }
    }

    private void enableFlagshipDisplayMode() {
        Window window = getWindow();
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        WindowCompat.setDecorFitsSystemWindows(window, false);

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            WindowManager.LayoutParams lp = window.getAttributes();
            lp.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            window.setAttributes(lp);
        }

        requestHighestRefreshRate();
        applyImmersiveSystemBars();
    }

    private void requestHighestRefreshRate() {
        if (refreshRateApplied) return;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Display display = getDisplay();
            if (display != null) {
                Display.Mode current = display.getMode();
                Display.Mode best = current;
                for (Display.Mode mode : display.getSupportedModes()) {
                    if (mode.getPhysicalWidth() == current.getPhysicalWidth()
                        && mode.getPhysicalHeight() == current.getPhysicalHeight()
                        && mode.getRefreshRate() > best.getRefreshRate()) {
                        best = mode;
                    }
                }
                if (best.getModeId() != current.getModeId()) {
                    WindowManager.LayoutParams lp = getWindow().getAttributes();
                    lp.preferredDisplayModeId = best.getModeId();
                    getWindow().setAttributes(lp);
                }
                refreshRateApplied = true;
            }
        }
    }

    private void applyImmersiveSystemBars() {
        WindowInsetsControllerCompat controller =
            WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
        if (controller != null) {
            controller.setSystemBarsBehavior(
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            );
            controller.hide(WindowInsetsCompat.Type.systemBars());
        }
    }
}
`;

fs.writeFileSync(mainActPath, mainActJava, 'utf8');
console.log('Wrote optimized 120Hz Immersive MainActivity.java.');
