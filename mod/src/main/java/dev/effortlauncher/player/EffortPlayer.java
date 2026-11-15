package dev.effortlauncher.player;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.AccessibilityOnboardingScreen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.resources.Identifier;
import net.minecraftforge.client.ConfigScreenHandler;
import net.minecraftforge.client.event.AddGuiOverlayLayersEvent;
import net.minecraftforge.client.event.RegisterKeyMappingsEvent;
import net.minecraftforge.event.TickEvent;
import net.minecraftforge.fml.common.Mod;
import net.minecraftforge.fml.config.ModConfig;
import net.minecraftforge.fml.javafmlmod.FMLJavaModLoadingContext;
import org.jspecify.annotations.Nullable;

/**
 * Мод «плеер в игре» для effortlauncher: что играет в системе — поверх игры, с кнопками на
 * клавишах и своими настройками. Только клиент (см. mods.toml): серверу он не нужен.
 */
@Mod(EffortPlayer.MODID)
public final class EffortPlayer {
    public static final String MODID = "effortplayer";
    /**
     * Для проверки без рук (smoke-тест лаунчера): {@code -Deffortplayer.debug.open=panel}
     * (visualizer, general, layout) — открыть этот экран настроек, как только покажется меню.
     */
    private static @Nullable String openOnTitle = System.getProperty("effortplayer.debug.open");

    public EffortPlayer(FMLJavaModLoadingContext context) {
        context.registerConfig(ModConfig.Type.CLIENT, PlayerConfig.SPEC);
        // «Настроить» в списке модов открывает наш экран.
        context.registerExtensionPoint(ConfigScreenHandler.ConfigScreenFactory.class,
            () -> new ConfigScreenHandler.ConfigScreenFactory(SettingsScreen::new));

        RegisterKeyMappingsEvent.BUS.addListener(Keys::register);
        TickEvent.ClientTickEvent.Post.BUS.addListener(event -> {
            Keys.tick();
            Minecraft minecraft = Minecraft.getInstance();
            // Первый запуск начинается с экрана приветствия, а не с меню — годится и он.
            var screen = minecraft.gui.screen();
            if (openOnTitle != null
                && (screen instanceof TitleScreen || screen instanceof AccessibilityOnboardingScreen)) {
                minecraft.gui.setScreen(openOnTitle.equals("layout")
                    ? new LayoutScreen(screen)
                    : SettingsScreen.onTab(screen, openOnTitle));
                openOnTitle = null;
            }
        });
        // Свой слой поверх всего HUD.
        AddGuiOverlayLayersEvent.BUS.addListener(event -> event.getLayeredDraw()
            .add(Identifier.fromNamespaceAndPath(MODID, "player"), Hud::extract));

        Bridge.start();
    }
}
