package dev.effortlauncher.player;

import net.minecraftforge.common.ForgeConfigSpec;

/**
 * Настройки плеера — файл {@code config/effortplayer-client.toml} в папке игры. Меняются на
 * экране настроек мода (Моды → effortlauncher player → Настроить) или в файле руками.
 */
public final class PlayerConfig {
    /** Угол (или середина края) экрана, от которого отсчитывается отступ. */
    public enum Anchor {
        TOP_LEFT, TOP_CENTER, TOP_RIGHT, BOTTOM_LEFT, BOTTOM_RIGHT;

        public boolean right() {
            return this == TOP_RIGHT || this == BOTTOM_RIGHT;
        }

        public boolean bottom() {
            return this == BOTTOM_LEFT || this == BOTTOM_RIGHT;
        }

        public boolean center() {
            return this == TOP_CENTER;
        }
    }

    /** Когда плеер прятать. */
    public enum AutoHide {
        /** Всегда виден, даже если ничего не играет. */
        NEVER,
        /** Ничего не играет — не виден. */
        NOTHING_PLAYING,
        /** Не виден и на паузе. */
        PAUSED
    }

    /** Как плеер выглядит: всё сразу или в одну строку. */
    public enum Style {
        FULL, COMPACT
    }

    private static final ForgeConfigSpec.Builder BUILDER = new ForgeConfigSpec.Builder();

    public static final ForgeConfigSpec.BooleanValue ENABLED = BUILDER
        .comment("Показывать плеер в игре")
        .define("enabled", true);
    public static final ForgeConfigSpec.EnumValue<Style> STYLE = BUILDER
        .comment("FULL — обложка, название, исполнитель, прогресс; COMPACT — одна строка")
        .defineEnum("style", Style.FULL);
    public static final ForgeConfigSpec.EnumValue<Anchor> ANCHOR = BUILDER
        .comment("Где на экране")
        .defineEnum("anchor", Anchor.TOP_RIGHT);
    public static final ForgeConfigSpec.IntValue OFFSET_X = BUILDER
        .comment("Отступ от края по горизонтали, точки интерфейса")
        .defineInRange("offsetX", 6, 0, 400);
    public static final ForgeConfigSpec.IntValue OFFSET_Y = BUILDER
        .comment("Отступ от края по вертикали, точки интерфейса")
        .defineInRange("offsetY", 6, 0, 400);
    public static final ForgeConfigSpec.IntValue SCALE = BUILDER
        .comment("Размер, %")
        .defineInRange("scale", 100, 50, 200);
    public static final ForgeConfigSpec.IntValue OPACITY = BUILDER
        .comment("Непрозрачность фона, %")
        .defineInRange("opacity", 75, 0, 100);
    public static final ForgeConfigSpec.BooleanValue SHOW_COVER = BUILDER
        .comment("Обложка")
        .define("showCover", true);
    public static final ForgeConfigSpec.BooleanValue SHOW_PROGRESS = BUILDER
        .comment("Полоса прогресса и время")
        .define("showProgress", true);
    public static final ForgeConfigSpec.BooleanValue SHOW_VISUALIZER = BUILDER
        .comment("Визуализатор: полоски спектра того, что звучит в системе")
        .define("showVisualizer", true);
    public static final ForgeConfigSpec.IntValue VISUALIZER_BARS = BUILDER
        .comment("Полосок визуализатора на канал")
        .defineInRange("visualizerBars", 12, 4, 32);
    public static final ForgeConfigSpec.EnumValue<AutoHide> AUTO_HIDE = BUILDER
        .comment("Когда прятать: NEVER, NOTHING_PLAYING, PAUSED")
        .defineEnum("autoHide", AutoHide.NOTHING_PLAYING);
    public static final ForgeConfigSpec.BooleanValue HIDE_IN_SCREENS = BUILDER
        .comment("Прятать, когда открыт инвентарь, чат или меню")
        .define("hideInScreens", false);
    public static final ForgeConfigSpec.BooleanValue LAUNCHER_ACCENT = BUILDER
        .comment("Цвет акцента — как в лаунчере (иначе — accent ниже)")
        .define("launcherAccent", true);
    public static final ForgeConfigSpec.ConfigValue<String> ACCENT = BUILDER
        .comment("Свой цвет акцента, #rrggbb")
        .define("accent", "#4ee38a", value -> value instanceof String text && parseColor(text) >= 0);

    public static final ForgeConfigSpec SPEC = BUILDER.build();

    private PlayerConfig() {}

    /** Цвет акцента без прозрачности (0xRRGGBB). */
    public static int accent() {
        if (LAUNCHER_ACCENT.get()) {
            int launcher = parseColor(System.getProperty("effortlauncher.accent", ""));
            if (launcher >= 0) return launcher;
        }
        int own = parseColor(ACCENT.get());
        return own >= 0 ? own : 0x4EE38A;
    }

    /** «#rrggbb» → 0xRRGGBB; не цвет — -1. */
    public static int parseColor(String text) {
        String hex = text.startsWith("#") ? text.substring(1) : text;
        if (hex.length() != 6) return -1;
        try {
            return Integer.parseInt(hex, 16);
        } catch (NumberFormatException err) {
            return -1;
        }
    }
}
