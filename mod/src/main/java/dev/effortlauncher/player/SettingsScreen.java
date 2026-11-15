package dev.effortlauncher.player;

import java.util.Locale;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractSliderButton;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.CycleButton;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.options.controls.KeyBindsScreen;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraftforge.common.ForgeConfigSpec;
import org.jspecify.annotations.Nullable;

/**
 * Настройки плеера по вкладкам: «Панель», «Визуализатор», «Общее». Слева — кнопки и ползунки,
 * справа — превью: всё применяется сразу, и видно, что выйдет. Где плеер на экране —
 * «Расположить…» ({@link LayoutScreen}): там панель и визуализатор таскаются мышью.
 * Сохраняется на выходе.
 */
public final class SettingsScreen extends Screen {
    private enum Tab { PANEL, VISUALIZER, GENERAL }

    private static final int H = 20;
    private static final int SIDE = 10;
    /** Уже этого превью не рисуем — тесно. */
    private static final int PREVIEW_MIN = 120;
    private static final int ROW = 23;
    private static final int TOP = 52;

    /** Последняя открытая вкладка — при следующем открытии с неё и начинаем. */
    private static Tab tab = Tab.PANEL;

    private final @Nullable Screen parent;
    /** Ширина кнопки: подстраивается, чтобы справа влезло превью. */
    private int w = 150;
    private int previewX;

    /** Настройки сразу на вкладке {@code name} (panel, visualizer, general). */
    public static SettingsScreen onTab(@Nullable Screen parent, String name) {
        for (Tab item : Tab.values()) {
            if (item.name().equalsIgnoreCase(name)) tab = item;
        }
        return new SettingsScreen(parent);
    }

    public SettingsScreen(@Nullable Screen parent) {
        super(Component.translatable("effortplayer.settings.title"));
        this.parent = parent;
    }

    @Override
    protected void init() {
        // Две колонки кнопок слева, превью справа; на узком экране кнопки ужимаются до 120.
        w = Math.max(120, Math.min(150, (this.width - SIDE * 3 - 6 - PREVIEW_MIN - 20) / 2));
        int left = SIDE, right = SIDE + w + 6;
        previewX = right + w + SIDE + 10;

        // Вкладки — кнопками в ряд над колонками; открытая неактивна.
        Tab[] tabs = Tab.values();
        int tabW = (w * 2 + 6 - 4 * (tabs.length - 1)) / tabs.length, tabsLeft = left;
        for (int i = 0; i < tabs.length; i++) {
            Tab item = tabs[i];
            Button button = Button.builder(
                    Component.translatable("effortplayer.tab." + item.name().toLowerCase(Locale.ROOT)),
                    b -> {
                        tab = item;
                        rebuildWidgets();
                    })
                .bounds(tabsLeft + i * (tabW + 4), 26, tabW, H)
                .build();
            button.active = item != tab;
            addRenderableWidget(button);
        }

        switch (tab) {
            case PANEL -> {
                addRenderableWidget(cycle(left, row(0), "style", PlayerConfig.STYLE, PlayerConfig.Style.values()));
                addRenderableWidget(onOff(left, row(1), "showCover", PlayerConfig.SHOW_COVER));
                addRenderableWidget(onOff(left, row(2), "showProgress", PlayerConfig.SHOW_PROGRESS));
                addRenderableWidget(onOff(left, row(3), "border", PlayerConfig.BORDER));
                addRenderableWidget(onOff(left, row(4), "stripe", PlayerConfig.STRIPE));
                addRenderableWidget(new IntSlider(w, right, row(0), "width", PlayerConfig.PANEL_WIDTH, 110, 320, ""));
                addRenderableWidget(new IntSlider(w, right, row(1), "scale", PlayerConfig.SCALE, 50, 200, "%"));
                addRenderableWidget(new IntSlider(w, right, row(2), "opacity", PlayerConfig.OPACITY, 0, 100, "%"));
            }
            case VISUALIZER -> {
                addRenderableWidget(onOff(left, row(0), "showVisualizer", PlayerConfig.SHOW_VISUALIZER));
                addRenderableWidget(cycle(left, row(1), "visStyle", PlayerConfig.VIS_STYLE, PlayerConfig.VisualizerStyle.values()));
                addRenderableWidget(cycle(left, row(2), "visLayout", PlayerConfig.VIS_LAYOUT, PlayerConfig.VisualizerLayout.values()));
                addRenderableWidget(cycle(left, row(3), "visColor", PlayerConfig.VIS_COLOR, PlayerConfig.VisualizerColor.values()));
                CycleButton<Boolean> attached = CycleButton.onOffBuilder(PlayerConfig.VIS_ATTACHED.get())
                    .create(left, row(4), w, H, label("visAttached"), (button, on) -> {
                        PlayerConfig.VIS_ATTACHED.set(on);
                        rebuildWidgets(); // ширина своя — только у отдельного
                    });
                addRenderableWidget(attached);
                addRenderableWidget(onOff(left, row(5), "visBackground", PlayerConfig.VIS_BACKGROUND));
                addRenderableWidget(new IntSlider(w, right, row(0), "visBars", PlayerConfig.VISUALIZER_BARS, 4, 64, ""));
                addRenderableWidget(new IntSlider(w, right, row(1), "visHeight", PlayerConfig.VIS_HEIGHT, 4, 96, ""));
                IntSlider width = new IntSlider(w, right, row(2), "visWidth", PlayerConfig.VIS_WIDTH, 40, 480, "");
                width.active = !PlayerConfig.VIS_ATTACHED.get();
                addRenderableWidget(width);
                addRenderableWidget(new IntSlider(w, right, row(3), "visGap", PlayerConfig.VIS_GAP, 0, 80, "%"));
                addRenderableWidget(new IntSlider(w, right, row(4), "visSmooth", PlayerConfig.VIS_SMOOTH, 0, 90, "%"));
                addRenderableWidget(new IntSlider(w, right, row(5), "visOpacity", PlayerConfig.VIS_OPACITY, 10, 100, "%"));
            }
            case GENERAL -> {
                addRenderableWidget(onOff(left, row(0), "enabled", PlayerConfig.ENABLED));
                addRenderableWidget(cycle(left, row(1), "autoHide", PlayerConfig.AUTO_HIDE, PlayerConfig.AutoHide.values()));
                addRenderableWidget(onOff(left, row(2), "hideInScreens", PlayerConfig.HIDE_IN_SCREENS));
                addRenderableWidget(onOff(right, row(0), "launcherAccent", PlayerConfig.LAUNCHER_ACCENT));
                addRenderableWidget(Button.builder(Component.translatable("effortplayer.settings.keys"),
                        b -> Minecraft.getInstance().gui.setScreen(new KeyBindsScreen(this, Minecraft.getInstance().options)))
                    .bounds(right, row(1), w, H)
                    .build());
            }
        }

        int bottom = this.height - 28;
        addRenderableWidget(Button.builder(Component.translatable("effortplayer.settings.layout"),
                b -> Minecraft.getInstance().gui.setScreen(new LayoutScreen(this)))
            .bounds(left, bottom, w, H)
            .build());
        addRenderableWidget(Button.builder(CommonComponents.GUI_DONE, b -> onClose())
            .bounds(right, bottom, w, H)
            .build());
    }

    private static int row(int index) {
        return TOP + index * ROW;
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float a) {
        super.extractRenderState(graphics, mouseX, mouseY, a);
        graphics.text(this.font, this.title, SIDE, 10, 0xFFFFFFFF, true);
        int previewW = this.width - previewX - SIDE;
        if (previewW < PREVIEW_MIN) return;
        int top = 26, bottom = this.height - 34;
        graphics.text(this.font, Component.translatable("effortplayer.settings.preview"), previewX, top, 0xFF8C8C8C, false);
        graphics.outline(previewX, top + 12, previewW, bottom - top - 12, 0x40FFFFFF);
        Hud.drawPreview(graphics, previewX + 6, top + 18, previewW - 12, bottom - top - 24);
    }

    @Override
    public void onClose() {
        PlayerConfig.SPEC.save();
        Minecraft.getInstance().gui.setScreen(this.parent);
    }

    private static Component label(String name) {
        return Component.translatable("effortplayer.option." + name);
    }

    private CycleButton<Boolean> onOff(int x, int y, String name, ForgeConfigSpec.BooleanValue value) {
        return CycleButton.onOffBuilder(value.get())
            .create(x, y, w, H, label(name), (button, on) -> value.set(on));
    }

    private <E extends Enum<E>> CycleButton<E> cycle(
        int x, int y, String name, ForgeConfigSpec.EnumValue<E> value, E[] options
    ) {
        return CycleButton.<E>builder(
                option -> Component.translatable(
                    "effortplayer.option." + name + "." + option.name().toLowerCase(Locale.ROOT)),
                value.get())
            .withValues(options)
            .create(x, y, w, H, label(name), (button, option) -> value.set(option));
    }

    /** Ползунок целого числа, сразу пишущий в настройку. */
    private static final class IntSlider extends AbstractSliderButton {
        private final String name;
        private final ForgeConfigSpec.IntValue target;
        private final int min;
        private final int max;
        private final String unit;

        IntSlider(int width, int x, int y, String name, ForgeConfigSpec.IntValue target, int min, int max, String unit) {
            super(x, y, width, H, Component.empty(),
                (Math.max(min, Math.min(max, target.get())) - min) / (double) (max - min));
            this.name = name;
            this.target = target;
            this.min = min;
            this.max = max;
            this.unit = unit;
            updateMessage();
        }

        private int current() {
            return min + (int) Math.round(this.value * (max - min));
        }

        @Override
        protected void updateMessage() {
            setMessage(label(name).copy().append(": " + current() + unit));
        }

        @Override
        protected void applyValue() {
            target.set(current());
        }
    }
}
