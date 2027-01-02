package com.chivalrychess.chess;

import android.app.GameManager;
import android.app.GameState;
import android.app.NativeActivity;
import android.content.Context;
import android.os.Build;
import android.os.Bundle;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.view.Display;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

// 100% PURE NATIVE VULKAN ANDROID HOST (ZERO WebView, ZERO Chromium, ZERO JavaScript!)
// Unlocks 120Hz display refresh rate, sustained Adreno 650 Game Mode & edge-to-edge fullscreen.
public class MainActivity extends NativeActivity {
    private float maxDisplayHz = 120f;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        configureHighRefreshRate();
        configureGameMode();
        applyImmersiveMode();
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        super.surfaceCreated(holder);
        applySurface120Hz(holder.getSurface());
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            applyImmersiveMode();
        }
    }

    private void configureHighRefreshRate() {
        try {
            Display display = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                ? getDisplay()
                : getWindowManager().getDefaultDisplay();
            if (display == null) return;
            Display.Mode best = display.getMode();
            for (Display.Mode m : display.getSupportedModes()) {
                if (m.getPhysicalWidth() == best.getPhysicalWidth()
                    && m.getPhysicalHeight() == best.getPhysicalHeight()
                    && m.getRefreshRate() > best.getRefreshRate()) {
                    best = m;
                }
            }
            maxDisplayHz = Math.max(60f, best.getRefreshRate());
            WindowManager.LayoutParams lp = getWindow().getAttributes();
            lp.preferredDisplayModeId = best.getModeId();
            lp.preferredRefreshRate = maxDisplayHz;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                lp.layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            }
            getWindow().setAttributes(lp);
        } catch (Throwable ignored) {}
    }

    private void applySurface120Hz(Surface surface) {
        if (surface == null) return;
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                surface.setFrameRate(
                    maxDisplayHz,
                    Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE,
                    Surface.CHANGE_FRAME_RATE_ALWAYS
                );
            } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                surface.setFrameRate(maxDisplayHz, Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE);
            }
        } catch (Throwable ignored) {}
    }

    private void configureGameMode() {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                GameManager gm = getSystemService(GameManager.class);
                if (gm != null) {
                    gm.setGameState(new GameState(false, GameState.MODE_GAMEPLAY_UNINTERRUPTIBLE));
                }
            }
        } catch (Throwable ignored) {}
    }

    private void applyImmersiveMode() {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                getWindow().setDecorFitsSystemWindows(false);
                WindowInsetsController c = getWindow().getInsetsController();
                if (c != null) {
                    c.hide(WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars());
                    c.setSystemBarsBehavior(
                        WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                    );
                }
            } else {
                getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                        | View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                );
            }
        } catch (Throwable ignored) {}
    }

    // Native Rust JNI entry point for crisp tactile medieval haptics on Android 8-15!
    // pattern: 0=Select, 1=Move, 2=Step, 3=Capture, 4=Castle, 5=Check, 6=Victory/Promo, 7=LowClock
    public void triggerHaptic(int pattern) {
        try {
            Vibrator vib = null;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                VibratorManager vm = (VibratorManager) getSystemService(Context.VIBRATOR_MANAGER_SERVICE);
                if (vm != null) {
                    vib = vm.getDefaultVibrator();
                }
            } else {
                vib = (Vibrator) getSystemService(Context.VIBRATOR_SERVICE);
            }
            if (vib == null || !vib.hasVibrator()) return;

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                VibrationEffect effect;
                switch (pattern) {
                    case 0: // Select / Pickup
                        effect = VibrationEffect.createOneShot(10, 72);
                        break;
                    case 1: // Piece Move / Stone Thud
                        effect = VibrationEffect.createOneShot(18, 125);
                        break;
                    case 2: // March Footstep
                        effect = VibrationEffect.createOneShot(7, 48);
                        break;
                    case 3: // Steel Capture Clash (double-strike!)
                        effect = VibrationEffect.createWaveform(
                            new long[]{0, 24, 24, 34},
                            new int[]{0, 235, 0, 180},
                            -1
                        );
                        break;
                    case 4: // Castle (twin stone rook slam)
                        effect = VibrationEffect.createWaveform(
                            new long[]{0, 18, 42, 22},
                            new int[]{0, 155, 0, 195},
                            -1
                        );
                        break;
                    case 5: // Check Warning Horn
                        effect = VibrationEffect.createWaveform(
                            new long[]{0, 32, 48, 44},
                            new int[]{0, 215, 0, 255},
                            -1
                        );
                        break;
                    case 6: // Victory / Promotion Fanfare
                        effect = VibrationEffect.createWaveform(
                            new long[]{0, 20, 36, 28, 44, 58},
                            new int[]{0, 150, 0, 205, 0, 255},
                            -1
                        );
                        break;
                    default: // 7 = Low Clock Tick / Subtle Tap
                        effect = VibrationEffect.createOneShot(9, 85);
                        break;
                }
                vib.vibrate(effect);
            } else {
                vib.vibrate(pattern == 3 || pattern == 5 ? 36 : 14);
            }
        } catch (Throwable ignored) {}
    }
}
