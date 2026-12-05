// 从 26.3 客户端 jar 导出创造物品栏数据：标签页、物品栈、双语 tooltip、搜索文本、物品标签。
// 构建脚本见 build.mjs，使用 JDK 25 编译运行。
import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.reflect.TypeToken;
import net.minecraft.ChatFormatting;
import net.minecraft.SharedConstants;
import net.minecraft.core.Holder;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.component.DataComponentPatch;
import net.minecraft.core.component.DataComponents;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.locale.Language;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FormattedText;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.RegistryLayer;
import net.minecraft.server.packs.PackLocationInfo;
import net.minecraft.server.packs.PackResources;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.metadata.MetadataSectionType;
import net.minecraft.server.packs.repository.PackSource;
import net.minecraft.server.packs.resources.IoSupplier;
import net.minecraft.server.packs.resources.ResourceManager;
import net.minecraft.tags.TagLoader;
import net.minecraft.util.ARGB;
import net.minecraft.util.FormattedCharSequence;
import net.minecraft.util.Unit;
import net.minecraft.world.entity.EquipmentSlotGroup;
import net.minecraft.world.entity.ai.attributes.Attribute;
import net.minecraft.world.entity.ai.attributes.AttributeModifier;
import net.minecraft.world.entity.ai.attributes.Attributes;
import net.minecraft.world.flag.FeatureFlags;
import net.minecraft.world.item.CreativeModeTab;
import net.minecraft.world.item.CreativeModeTabs;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.item.TooltipFlag;
import net.minecraft.world.item.alchemy.PotionContents;
import net.minecraft.world.item.component.BlockItemStateProperties;
import net.minecraft.world.item.component.FireworkExplosion;
import net.minecraft.world.item.component.ItemAttributeModifiers;
import net.minecraft.world.item.component.TooltipDisplay;

import java.io.InputStream;
import java.io.OutputStreamWriter;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.text.DecimalFormat;
import java.text.DecimalFormatSymbols;
import java.util.ArrayList;
import java.util.Enumeration;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

public final class DumpCreative {
    private static final String VERSION = "26.3";
    /** 玩家默认攻击力 / 攻速，用于复刻带玩家上下文时的属性 tooltip。 */
    private static final double BASE_ATTACK_DAMAGE = 1.0;
    private static final double BASE_ATTACK_SPEED = 4.0;
    private static final int FLAG_ITALIC = 1;
    private static final int FLAG_BOLD = 2;
    private static final int FLAG_UNDERLINE = 4;
    private static final int FLAG_STRIKE = 8;
    private static final int FLAG_OBFUSCATED = 16;
    private static final Gson GSON = new GsonBuilder().disableHtmlEscaping().create();
    private static final DecimalFormat ATTRIBUTE_FORMAT =
            new DecimalFormat("#.##", new DecimalFormatSymbols(Locale.US));

    /** 只读 jar 的 SERVER_DATA 资源包，供注册表与标签加载使用。 */
    private static final class ZipPack implements PackResources {
        private final ZipFile zip;
        private final PackLocationInfo info =
                new PackLocationInfo("vanilla", Component.literal("Vanilla"), PackSource.BUILT_IN, Optional.empty());

        ZipPack(ZipFile zip) {
            this.zip = zip;
        }

        @Override
        public IoSupplier<InputStream> getResource(PackType type, Identifier id) {
            ZipEntry entry = zip.getEntry(type.getDirectory() + "/" + id.getNamespace() + "/" + id.getPath());
            return entry == null ? null : IoSupplier.create(zip, entry);
        }

        @Override
        public void listResources(PackType type, String namespace, String path, ResourceOutput output) {
            String prefix = type.getDirectory() + "/" + namespace + "/" + (path.isEmpty() ? "" : path + "/");
            for (Enumeration<? extends ZipEntry> entries = zip.entries(); entries.hasMoreElements(); ) {
                ZipEntry entry = entries.nextElement();
                String name = entry.getName();
                if (entry.isDirectory() || !name.startsWith(prefix) || name.endsWith(".mcmeta")) {
                    continue;
                }
                String relative = name.substring(prefix.length());
                output.accept(Identifier.fromNamespaceAndPath(namespace,
                                path.isEmpty() ? relative : path + "/" + relative),
                        IoSupplier.create(zip, entry));
            }
        }

        @Override
        public Set<String> getNamespaces(PackType type) {
            return Set.of("minecraft");
        }

        @Override
        public PackLocationInfo location() {
            return info;
        }

        @Override
        public IoSupplier<InputStream> getRootResource(String... parts) {
            return null;
        }

        @Override
        public <T> T getMetadataSection(MetadataSectionType<T> type) {
            return null;
        }

        @Override
        public void close() {
        }
    }

    /** 无客户端环境下的语言表注入。 */
    private static final class MapLang extends Language {
        private final Map<String, String> map;

        MapLang(Map<String, String> map) {
            this.map = map;
        }

        @Override
        public String getOrDefault(String key, String def) {
            return map.getOrDefault(key, def);
        }

        @Override
        public boolean has(String key) {
            return map.containsKey(key);
        }

        @Override
        public boolean isDefaultRightToLeft() {
            return false;
        }

        @Override
        public FormattedCharSequence getVisualOrder(FormattedText text) {
            return FormattedCharSequence.forward(text.getString(), Style.EMPTY);
        }
    }

    private record StackKey(Identifier item, DataComponentPatch patch) {
    }

    private record TabInfo(CreativeModeTab tab, List<Integer> items) {
    }

    private static final class Tables {
        final Map<String, Integer> itemIndex = new LinkedHashMap<>();
        final List<String> items = new ArrayList<>();
        final Map<String, Integer> tagIndex = new LinkedHashMap<>();
        final List<String> tags = new ArrayList<>();
        final Map<StackKey, Integer> stackIndex = new LinkedHashMap<>();
        final List<ItemStack> stacks = new ArrayList<>();
        final List<TabInfo> tabs = new ArrayList<>();
        final List<Integer> search = new ArrayList<>();
        final List<Integer> hotbar = new ArrayList<>();

        int item(String id) {
            Integer existing = itemIndex.get(id);
            if (existing != null) {
                return existing;
            }
            items.add(id);
            itemIndex.put(id, items.size() - 1);
            return items.size() - 1;
        }

        int tag(String id) {
            Integer existing = tagIndex.get(id);
            if (existing != null) {
                return existing;
            }
            tags.add(id);
            tagIndex.put(id, tags.size() - 1);
            return tags.size() - 1;
        }

        int stack(ItemStack stack) {
            StackKey key = new StackKey(BuiltInRegistries.ITEM.getKey(stack.getItem()), stack.getComponentsPatch());
            Integer existing = stackIndex.get(key);
            if (existing != null) {
                return existing;
            }
            stacks.add(stack);
            stackIndex.put(key, stacks.size() - 1);
            return stacks.size() - 1;
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 3) {
            System.err.println("usage: DumpCreative <client.jar> <zh_cn.json> <output.json>");
            System.exit(1);
        }
        Path jarPath = Path.of(args[0]);
        Path zhCnPath = Path.of(args[1]);
        Path output = Path.of(args[2]);

        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();

        Map<String, String> enUs = readJsonMap(readJarEntry(jarPath, "assets/minecraft/lang/en_us.json"));
        Map<String, String> zhCn = readJsonMap(Files.readAllBytes(zhCnPath));
        MapLang enLang = new MapLang(enUs);
        MapLang zhLang = new MapLang(zhCn);

        try (ZipFile zip = new ZipFile(jarPath.toFile())) {
            ResourceManager resources = new net.minecraft.server.packs.resources.MultiPackResourceManager(
                    PackType.SERVER_DATA, List.<PackResources>of(new ZipPack(zip)));
            RegistryAccess.Frozen registries = loadRegistries(resources);
            bindComponents(registries);

            Language.inject(enLang);
            if (!CreativeModeTabs.tryRebuildTabContents(FeatureFlags.VANILLA_SET, true, registries)) {
                throw new IllegalStateException("creative tabs rebuild failed");
            }

            Tables tables = new Tables();
            collectStacks(tables);

            JsonObject root = new JsonObject();
            root.addProperty("version", VERSION);
            root.add("stacks", stacksJson(tables, registries, enLang, zhLang));
            root.add("items", strings(tables.items));
            root.add("tags", strings(tables.tags));
            root.add("tabs", tabsJson(tables, enLang, zhLang));
            root.add("search", indices(tables.search));
            root.add("hotbar", indices(tables.hotbar));
            JsonObject strings = new JsonObject();
            strings.add("binSlot", localized(Component.translatable("inventory.binSlot"), enLang, zhLang));
            root.add("strings", strings);

            if (output.getParent() != null) {
                Files.createDirectories(output.getParent());
            }
            try (Writer writer = new OutputStreamWriter(Files.newOutputStream(output), StandardCharsets.UTF_8)) {
                GSON.toJson(root, writer);
            }
            System.out.println("stacks=" + tables.stacks.size() + " tabs=" + tables.tabs.size()
                    + " search=" + tables.search.size() + " tags=" + tables.tags.size()
                    + " items=" + tables.items.size());
        }
    }

    /** 复刻游戏侧加载顺序：静态标签 → 世界注册表 → 全部标签 → 数据组件。 */
    private static RegistryAccess.Frozen loadRegistries(ResourceManager resources) {
        var layered = RegistryLayer.createRegistryAccess();
        var staticTags = TagLoader.loadTagsForExistingRegistries(resources, layered.getLayer(RegistryLayer.STATIC));
        var lookups = TagLoader.buildUpdatedLookups(layered.getAccessForLoading(RegistryLayer.WORLD), staticTags);
        var world = RegistryDataLoader.load(resources, lookups, RegistryDataLoader.WORLD_REGISTRIES,
                Runnable::run).join();
        layered = layered.replaceFrom(RegistryLayer.WORLD, world);
        RegistryAccess.Frozen composite = layered.compositeAccess();
        TagLoader.loadTagsForExistingRegistries(resources, composite).forEach(Registry.PendingTags::apply);
        return composite;
    }

    private static void bindComponents(RegistryAccess.Frozen registries) {
        for (var pending : BuiltInRegistries.DATA_COMPONENT_INITIALIZERS.build(registries)) {
            pending.apply();
        }
    }

    private static void collectStacks(Tables tables) {
        for (CreativeModeTab tab : CreativeModeTabs.allTabs()) {
            List<Integer> items = new ArrayList<>();
            for (ItemStack stack : tab.getDisplayItems()) {
                items.add(tables.stack(stack));
            }
            tables.tabs.add(new TabInfo(tab, items));
        }
        for (ItemStack stack : CreativeModeTabs.searchTab().getDisplayItems()) {
            tables.search.add(tables.stack(stack));
        }
        // 空白已保存快捷栏的锁定占位：纸 + 锁定组件 + 提示文本。
        for (int index = 0; index < 9; index++) {
            ItemStack stack = new ItemStack(Items.PAPER);
            stack.set(DataComponents.CREATIVE_SLOT_LOCK, Unit.INSTANCE);
            stack.set(DataComponents.ITEM_NAME, Component.translatable("inventory.hotbarInfo",
                    Component.literal("C"), Component.literal(String.valueOf(index + 1))));
            tables.hotbar.add(tables.stack(stack));
        }
        // 标签图标可能不在任何标签内容里，补进栈表。
        for (CreativeModeTab tab : CreativeModeTabs.allTabs()) {
            tables.stack(tab.getIconItem());
        }
    }

    private static JsonArray stacksJson(Tables tables, RegistryAccess.Frozen registries,
                                        MapLang enLang, MapLang zhLang) {
        Item.TooltipContext context = Item.TooltipContext.of(registries);
        TooltipFlag flag = TooltipFlag.Default.NORMAL.asCreative();
        TooltipFlag advancedFlag = TooltipFlag.Default.ADVANCED.asCreative();
        JsonArray array = new JsonArray();
        for (ItemStack stack : tables.stacks) {
            JsonObject entry = new JsonObject();
            entry.addProperty("i", tables.item(BuiltInRegistries.ITEM.getKey(stack.getItem()).toString()));
            entry.addProperty("m", stack.getMaxStackSize());
            entry.addProperty("g", stack.hasFoil());
            var equippable = stack.get(DataComponents.EQUIPPABLE);
            if (equippable != null) {
                entry.addProperty("eq", equippable.slot().getSerializedName());
                equippable.assetId().ifPresent(asset -> entry.addProperty("eqa", asset.identifier().toString()));
            }
            if (stack.has(DataComponents.DYED_COLOR)) {
                entry.addProperty("dy", stack.get(DataComponents.DYED_COLOR).rgb());
            }
            if (stack.has(DataComponents.POTION_CONTENTS)) {
                entry.addProperty("po", stack.get(DataComponents.POTION_CONTENTS)
                        .getColorOr(PotionContents.BASE_POTION_COLOR) & 0xFFFFFF);
            }
            if (stack.has(DataComponents.FIREWORK_EXPLOSION)) {
                entry.addProperty("fw", fireworkTint(stack.get(DataComponents.FIREWORK_EXPLOSION)));
            }
            if (stack.has(DataComponents.BLOCK_STATE)) {
                BlockItemStateProperties state = stack.get(DataComponents.BLOCK_STATE);
                if (state != null && !state.isEmpty()) {
                    JsonObject properties = new JsonObject();
                    state.properties().forEach(properties::addProperty);
                    entry.add("bs", properties);
                }
            }

            Tooltip displayEn = displayTooltip(stack, context, flag, enLang);
            entry.add("te", spans(displayEn.base));
            entry.add("se", plainLines(searchTooltip(stack, context, flag, enLang)));
            if (!displayEn.attributes.isEmpty()) {
                entry.add("ae", spans(displayEn.attributes));
            }
            List<Component> advancedEn = advancedExtras(stack, context, flag, advancedFlag, enLang);
            if (!advancedEn.isEmpty()) {
                entry.add("axe", spans(advancedEn));
            }
            Tooltip displayZh = displayTooltip(stack, context, flag, zhLang);
            entry.add("tz", spans(displayZh.base));
            entry.add("sz", plainLines(searchTooltip(stack, context, flag, zhLang)));
            if (!displayZh.attributes.isEmpty()) {
                entry.add("az", spans(displayZh.attributes));
            }
            List<Component> advancedZh = advancedExtras(stack, context, flag, advancedFlag, zhLang);
            if (!advancedZh.isEmpty()) {
                entry.add("axz", spans(advancedZh));
            }

            List<Integer> tags = new ArrayList<>();
            stack.tags().map(tag -> tag.location().toString()).sorted().forEach(tag -> tags.add(tables.tag(tag)));
            if (!tags.isEmpty()) {
                entry.add("k", indices(tags));
            }
            array.add(entry);
        }
        return array;
    }

    /** 高级提示（F3+H）额外追加的行：耐久、物品 id、组件数量；普通模式没有这些行。 */
    private static List<Component> advancedExtras(ItemStack stack, Item.TooltipContext context,
                                                  TooltipFlag flag, TooltipFlag advancedFlag, MapLang lang) {
        Language.inject(lang);
        ItemStack hidden = stack.copy();
        TooltipDisplay display = stack.getOrDefault(DataComponents.TOOLTIP_DISPLAY, TooltipDisplay.DEFAULT);
        hidden.set(DataComponents.TOOLTIP_DISPLAY, display.withHidden(DataComponents.ATTRIBUTE_MODIFIERS, true));
        List<Component> normal = hidden.getTooltipLines(context, null, flag);
        List<Component> advanced = hidden.getTooltipLines(context, null, advancedFlag);
        if (advanced.size() <= normal.size()) {
            return List.of();
        }
        for (int index = 0; index < normal.size(); index++) {
            if (!advanced.get(index).equals(normal.get(index))) {
                return List.of();
            }
        }
        return new ArrayList<>(advanced.subList(normal.size(), advanced.size()));
    }


    private static int fireworkTint(FireworkExplosion explosion) {
        var colors = explosion.colors();
        if (colors.isEmpty()) {
            return -7697782;
        }
        if (colors.size() == 1) {
            return ARGB.opaque(colors.getInt(0));
        }
        int red = 0;
        int green = 0;
        int blue = 0;
        for (int index = 0; index < colors.size(); index++) {
            int color = colors.getInt(index);
            red += ARGB.red(color);
            green += ARGB.green(color);
            blue += ARGB.blue(color);
        }
        return ARGB.color(red / colors.size(), green / colors.size(), blue / colors.size());
    }

    private record Tooltip(List<Component> base, List<Component> attributes) {
    }

    private static Tooltip displayTooltip(ItemStack stack, Item.TooltipContext context,
                                          TooltipFlag flag, MapLang lang) {
        Language.inject(lang);
        ItemStack hidden = stack.copy();
        TooltipDisplay display = stack.getOrDefault(DataComponents.TOOLTIP_DISPLAY, TooltipDisplay.DEFAULT);
        hidden.set(DataComponents.TOOLTIP_DISPLAY, display.withHidden(DataComponents.ATTRIBUTE_MODIFIERS, true));
        List<Component> base = new ArrayList<>(hidden.getTooltipLines(context, null, flag));
        List<Component> attributes = new ArrayList<>();
        appendAttributeTooltips(stack, attributes);
        return new Tooltip(base, attributes);
    }

    /** 属性 tooltip 与 ItemStack.addAttributeTooltips 一致，仅把玩家基础值视为默认玩家。 */
    private static void appendAttributeTooltips(ItemStack stack, List<Component> out) {
        TooltipDisplay display = stack.getOrDefault(DataComponents.TOOLTIP_DISPLAY, TooltipDisplay.DEFAULT);
        if (!display.shows(DataComponents.ATTRIBUTE_MODIFIERS)) {
            return;
        }
        for (EquipmentSlotGroup group : EquipmentSlotGroup.values()) {
            java.util.concurrent.atomic.AtomicBoolean first = new java.util.concurrent.atomic.AtomicBoolean(true);
            stack.forEachModifier(group, (attribute, modifier, modifierDisplay) -> {
                if (modifierDisplay.type() == ItemAttributeModifiers.Display.Type.HIDDEN) {
                    return;
                }
                if (first.getAndSet(false)) {
                    out.add(Component.empty());
                    out.add(Component.translatable("item.modifiers." + group.getSerializedName())
                            .withStyle(ChatFormatting.GRAY));
                                    }
                switch (modifierDisplay.type()) {
                    case DEFAULT -> {
                        Component line = defaultAttributeLine(attribute, modifier);
                        if (line != null) {
                            out.add(line);
                        }
                    }
                    case OVERRIDE -> out.add(((ItemAttributeModifiers.Display.OverrideText) modifierDisplay).component());
                    default -> {
                    }
                }
            });
        }
    }

    private static Component defaultAttributeLine(Holder<Attribute> attribute, AttributeModifier modifier) {
        double amount = modifier.amount();
        boolean withBase = false;
        if (modifier.is(Item.BASE_ATTACK_DAMAGE_ID)) {
            amount += BASE_ATTACK_DAMAGE;
            withBase = true;
        } else if (modifier.is(Item.BASE_ATTACK_SPEED_ID)) {
            amount += BASE_ATTACK_SPEED;
            withBase = true;
        }
        double displayAmount = switch (modifier.operation()) {
            case ADD_MULTIPLIED_BASE, ADD_MULTIPLIED_TOTAL -> amount * 100.0;
            default -> attribute.is(Attributes.KNOCKBACK_RESISTANCE) ? amount * 10.0 : amount;
        };
        String value = ATTRIBUTE_FORMAT.format(displayAmount);
        Component name = Component.translatable(attribute.value().getDescriptionId());
        if (withBase) {
            // 26.3 Display.Default：带基础值的行前导一个空格（CommonComponents.space()）。
            return CommonComponents.space()
                    .append(Component.translatable(
                            "attribute.modifier.equals." + modifier.operation().id(), value, name))
                    .withStyle(ChatFormatting.DARK_GREEN);
        }
        if (amount > 0.0) {
            return Component.translatable("attribute.modifier.plus." + modifier.operation().id(), value, name)
                    .withStyle(attribute.value().getStyle(true));
        }
        if (amount < 0.0) {
            return Component.translatable("attribute.modifier.take." + modifier.operation().id(),
                            ATTRIBUTE_FORMAT.format(-displayAmount), name)
                    .withStyle(attribute.value().getStyle(false));
        }
        // 原版 Display.Default.apply 对 0 值不输出任何行。
        return null;
    }

    private static List<String> searchTooltip(ItemStack stack, Item.TooltipContext context,
                                              TooltipFlag flag, MapLang lang) {
        Language.inject(lang);
        List<String> lines = new ArrayList<>();
        for (Component line : stack.getTooltipLines(context, null, flag)) {
            String text = ChatFormatting.stripFormatting(line.getString()).trim();
            if (!text.isEmpty()) {
                lines.add(text);
            }
        }
        return lines;
    }

    private static JsonArray plainLines(List<String> lines) {
        JsonArray array = new JsonArray();
        lines.forEach(array::add);
        return array;
    }

    private static JsonArray spans(List<Component> lines) {
        JsonArray array = new JsonArray();
        for (Component line : lines) {
            JsonArray runs = new JsonArray();
            for (Component part : line.toFlatList()) {
                String text = part.getString();
                if (text.isEmpty()) {
                    continue;
                }
                int color = part.getStyle().getColor() == null
                        ? 0xFFFFFFFF
                        : part.getStyle().getColor().getValue();
                int flags = 0;
                if (part.getStyle().isItalic()) {
                    flags |= FLAG_ITALIC;
                }
                if (part.getStyle().isBold()) {
                    flags |= FLAG_BOLD;
                }
                if (part.getStyle().isUnderlined()) {
                    flags |= FLAG_UNDERLINE;
                }
                if (part.getStyle().isStrikethrough()) {
                    flags |= FLAG_STRIKE;
                }
                if (part.getStyle().isObfuscated()) {
                    flags |= FLAG_OBFUSCATED;
                }
                JsonArray run = new JsonArray();
                run.add(text);
                run.add(color);
                run.add(flags);
                runs.add(run);
            }
            array.add(runs);
        }
        return array;
    }

    private static JsonArray tabsJson(Tables tables, MapLang enLang, MapLang zhLang) {
        JsonArray array = new JsonArray();
        for (TabInfo info : tables.tabs) {
            CreativeModeTab tab = info.tab();
            JsonObject entry = new JsonObject();
            entry.addProperty("id", BuiltInRegistries.CREATIVE_MODE_TAB.getKey(tab).getPath());
            entry.add("title", localized(tab.getDisplayName(), enLang, zhLang));
            entry.addProperty("row", tab.row() == CreativeModeTab.Row.TOP ? "top" : "bottom");
            entry.addProperty("col", tab.column());
            entry.addProperty("right", tab.isAlignedRight());
            entry.addProperty("kind", switch (tab.getType()) {
                case CATEGORY -> "category";
                case SEARCH -> "search";
                case HOTBAR -> "hotbar";
                case INVENTORY -> "inventory";
            });
            entry.addProperty("scroll", tab.canScroll());
            entry.addProperty("titleVisible", tab.showTitle());
            entry.addProperty("background", backgroundKey(tab.getBackgroundTexture()));
            entry.addProperty("icon", tables.stack(tab.getIconItem()));
            entry.add("items", indices(info.items()));
            array.add(entry);
        }
        return array;
    }

    private static String backgroundKey(Identifier texture) {
        String path = texture.getPath();
        if (path.endsWith("tab_inventory.png")) {
            return "inventory";
        }
        if (path.endsWith("tab_item_search.png")) {
            return "search";
        }
        return "items";
    }

    private static JsonObject localized(Component component, MapLang enLang, MapLang zhLang) {
        Language.inject(enLang);
        String en = component.getString();
        Language.inject(zhLang);
        String zh = component.getString();
        JsonObject entry = new JsonObject();
        entry.addProperty("en", en);
        entry.addProperty("zh", zh);
        return entry;
    }

    private static JsonArray indices(List<Integer> values) {
        JsonArray array = new JsonArray();
        values.forEach(array::add);
        return array;
    }

    private static JsonArray strings(List<String> values) {
        JsonArray array = new JsonArray();
        values.forEach(array::add);
        return array;
    }

    private static byte[] readJarEntry(Path jar, String name) throws Exception {
        try (ZipFile zip = new ZipFile(jar.toFile())) {
            ZipEntry entry = zip.getEntry(name);
            if (entry == null) {
                throw new IllegalStateException("missing jar entry " + name);
            }
            try (InputStream stream = zip.getInputStream(entry)) {
                return stream.readAllBytes();
            }
        }
    }

    private static Map<String, String> readJsonMap(byte[] bytes) {
        return GSON.fromJson(new String(bytes, StandardCharsets.UTF_8),
                new TypeToken<Map<String, String>>() {
                }.getType());
    }
}



