import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.blaze3d.platform.Lighting;
import com.mojang.math.Transformation;
import com.mojang.serialization.JsonOps;
import net.minecraft.client.model.Model;
import net.minecraft.client.model.geom.LayerDefinitions;
import net.minecraft.client.model.geom.ModelLayerLocation;
import net.minecraft.client.model.geom.ModelLayers;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.model.geom.PartPose;
import net.minecraft.client.model.geom.builders.CubeDeformation;
import net.minecraft.client.model.geom.builders.CubeDefinition;
import net.minecraft.client.model.geom.builders.LayerDefinition;
import net.minecraft.client.model.geom.builders.MaterialDefinition;
import net.minecraft.client.model.geom.builders.MeshDefinition;
import net.minecraft.client.model.geom.builders.PartDefinition;
import net.minecraft.client.model.geom.builders.UVPair;
import net.minecraft.client.model.object.banner.BannerFlagModel;
import net.minecraft.client.model.object.banner.BannerModel;
import net.minecraft.client.model.object.bell.BellModel;
import net.minecraft.client.model.object.book.BookModel;
import net.minecraft.client.model.object.chest.ChestModel;
import net.minecraft.client.model.object.equipment.ShieldModel;
import net.minecraft.client.model.object.projectile.TridentModel;
import net.minecraft.client.model.object.skull.DragonHeadModel;
import net.minecraft.client.model.object.skull.PiglinHeadModel;
import net.minecraft.client.model.object.skull.SkullModel;
import net.minecraft.client.model.object.skull.SkullModelBase;
import net.minecraft.client.model.object.statue.CopperGolemStatueModel;
import net.minecraft.client.renderer.Sheets;
import net.minecraft.client.renderer.special.ChestSpecialRenderer;
import net.minecraft.client.renderer.state.gui.GuiItemRenderState;
import net.minecraft.client.renderer.state.gui.pip.OversizedItemRenderState;
import net.minecraft.client.renderer.item.ItemStackRenderState;
import net.minecraft.client.resources.model.cuboid.ItemTransform;
import net.minecraft.core.Direction;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Unit;
import net.minecraft.world.item.DyeColor;
import net.minecraft.world.item.ItemDisplayContext;
import org.joml.Matrix3f;
import org.joml.Matrix4f;
import org.joml.Quaternionf;
import org.joml.Vector3f;
import org.joml.Vector3fc;

import javax.imageio.ImageIO;
import java.awt.image.BufferedImage;
import java.io.BufferedReader;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.Reader;
import java.io.Writer;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeMap;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/**
 * Dumps Minecraft 26.3 "special" item-model geometry / transforms / textures for the GUI
 * (display_context = gui) as machine-readable JSON, and cross-checks the transform chain
 * against the game's own ItemStackRenderState.visitExtents().
 *
 * Build:  javac -cp "<cp.txt>" -d out DumpSpecialModels.java
 * Run:    java -cp "out;<cp.txt>" DumpSpecialModels <jar> <assetsDir> <outJson>
 */
public final class DumpSpecialModels {
    // ---------------------------------------------------------------- basics
    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();
    private static ZipFile JAR;
    private static Path ASSETS;
    private static final Map<String, Object> REFLECT_CACHE = new HashMap<>();

    private static void log(String s) {
        System.out.println(s);
    }

    private static Field field(Class<?> c, String name) {
        try {
            Field f = c.getDeclaredField(name);
            f.setAccessible(true);
            return f;
        } catch (ReflectiveOperationException e) {
            throw new RuntimeException("No field " + c.getName() + "." + name, e);
        }
    }

    private static Object get(Object target, String name) {
        try {
            return field(target.getClass(), name).get(target);
        } catch (IllegalAccessException e) {
            throw new RuntimeException(e);
        }
    }

    private static Object staticField(Class<?> c, String name) {
        try {
            return field(c, name).get(null);
        } catch (IllegalAccessException e) {
            throw new RuntimeException(e);
        }
    }

    private static JsonArray vec(float x, float y, float z) {
        JsonArray a = new JsonArray();
        a.add(num(x));
        a.add(num(y));
        a.add(num(z));
        return a;
    }

    private static JsonArray ints(int... vals) {
        JsonArray a = new JsonArray();
        for (int v : vals) {
            a.add(v);
        }
        return a;
    }

    private static JsonArray floats(float... vals) {
        JsonArray a = new JsonArray();
        for (float v : vals) {
            a.add(round(v));
        }
        return a;
    }

    private static JsonArray strings(List<String> vals) {
        JsonArray a = new JsonArray();
        for (String v : vals) {
            a.add(v);
        }
        return a;
    }

    @SuppressWarnings("unchecked")
    private static List<ModelPart.Cube> partCubes(ModelPart part) {
        try {
            return (List<ModelPart.Cube>) field(ModelPart.class, "cubes").get(part);
        } catch (IllegalAccessException e) {
            throw new RuntimeException(e);
        }
    }

    @SuppressWarnings("unchecked")
    private static Map<String, ModelPart> partChildren(ModelPart part) {
        try {
            return (Map<String, ModelPart>) field(ModelPart.class, "children").get(part);
        } catch (IllegalAccessException e) {
            throw new RuntimeException(e);
        }
    }

    private static JsonArray vec(Vector3fc v) {
        return vec(v.x(), v.y(), v.z());
    }

    private static com.google.gson.JsonPrimitive num(float v) {
        if (v == (long) v && Math.abs(v) < 1e7F) {
            return new com.google.gson.JsonPrimitive((long) v);
        }
        return new com.google.gson.JsonPrimitive((double) v);
    }

    /** Serialize as a standard column-vector 4x4 matrix: rows[r][c] = coefficient of input c for output r. */
    private static JsonArray matrix(Matrix4f m) {
        JsonArray rows = new JsonArray(4);
        for (int r = 0; r < 4; r++) {
            JsonArray row = new JsonArray(4);
            for (int c = 0; c < 4; c++) {
                // JOML Matrix4f.get(a, b): transformPosition(p)_r = sum_c get(c, r) * p_c
                row.add(round(m.get(c, r)));
            }
            rows.add(row);
        }
        return rows;
    }

    private static JsonArray matrix3(Matrix3f m) {
        JsonArray rows = new JsonArray(3);
        for (int r = 0; r < 3; r++) {
            JsonArray row = new JsonArray(3);
            for (int c = 0; c < 3; c++) {
                row.add(round(m.get(c, r)));
            }
            rows.add(row);
        }
        return rows;
    }

    /** Rebuild a JOML matrix from the standard column-vector json serialization and check round-trip. */
    private static Matrix4f fromJson(JsonArray rows) {
        Matrix4f m = new Matrix4f();
        for (int r = 0; r < 4; r++) {
            JsonArray row = rows.get(r).getAsJsonArray();
            for (int c = 0; c < 4; c++) {
                m.set(c, r, row.get(c).getAsFloat());
            }
        }
        return m;
    }

    private static float maxAbsDiff(Matrix4f a, Matrix4f b) {
        Matrix4f d = new Matrix4f(a).mul(b.invertAffine(new Matrix4f()));
        float err = 0;
        for (int r = 0; r < 4; r++) {
            for (int c = 0; c < 4; c++) {
                float expect = r == c ? 1.0F : 0.0F;
                err = Math.max(err, Math.abs(d.get(c, r) - expect));
            }
        }
        return err;
    }

    private static com.google.gson.JsonPrimitive round(float v) {
        double d = Math.rint(v * 1_000_000.0) / 1_000_000.0;
        return new com.google.gson.JsonPrimitive(d);
    }

    private static String layerId(ModelLayerLocation l) {
        String base = l.model().toString();
        return "main".equals(l.layer()) ? base : base + "#" + l.layer();
    }

    // --------------------------------------------------------------- png size
    private static String normalizeTextureFile(String path) {
        if (path.endsWith(".png")) {
            return path.startsWith("textures/") ? "assets/minecraft/" + path : "assets/minecraft/textures/" + path;
        }
        return "assets/minecraft/textures/" + path + ".png";
    }

    private static int[] pngSize(String filePath) {
        ZipEntry e = JAR.getEntry(filePath);
        if (e == null) {
            return null;
        }
        try (InputStream in = JAR.getInputStream(e)) {
            BufferedImage img = ImageIO.read(in);
            return img == null ? null : new int[]{img.getWidth(), img.getHeight()};
        } catch (Exception ex) {
            return null;
        }
    }

    private static String readEntry(String name) {
        ZipEntry e = JAR.getEntry(name);
        if (e == null) {
            return null;
        }
        try (InputStream in = JAR.getInputStream(e)) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (Exception ex) {
            return null;
        }
    }

    private static JsonObject textureJson(String filePath) {
        JsonObject o = new JsonObject();
        o.addProperty("file", filePath);
        int[] size = pngSize(filePath);
        o.addProperty("exists", size != null);
        if (size != null) {
            JsonArray wh = new JsonArray(2);
            wh.add(size[0]);
            wh.add(size[1]);
            o.add("size", wh);
        }
        return o;
    }

    private static JsonObject spriteJson(net.minecraft.client.resources.model.sprite.SpriteId sprite) {
        JsonObject o = new JsonObject();
        String atlas = sprite.atlasLocation().toString();
        String tex = sprite.texture().toString();
        o.addProperty("sprite", tex);
        o.addProperty("atlas", atlas);
        String path = tex.substring(tex.indexOf(':') + 1);
        o.add("texture", textureJson(normalizeTextureFile(path)));
        return o;
    }

    private static JsonObject spriteJson(String atlas, String texturePath) {
        net.minecraft.resources.Identifier atlasId = net.minecraft.resources.Identifier.parse(atlas);
        net.minecraft.resources.Identifier texId = net.minecraft.resources.Identifier.withDefaultNamespace(texturePath);
        return spriteJson(new net.minecraft.client.resources.model.sprite.SpriteId(atlasId, texId));
    }

    // ------------------------------------------------------- baked model dump
    private static JsonObject poseJson(ModelPart part) {
        JsonObject p = new JsonObject();
        p.add("posPx", vec(part.x, part.y, part.z));
        p.add("posBlock", vec(part.x / 16.0F, part.y / 16.0F, part.z / 16.0F));
        p.add("rotRad", vec(part.xRot, part.yRot, part.zRot));
        p.add("rotDeg", vec((float) Math.toDegrees(part.xRot), (float) Math.toDegrees(part.yRot), (float) Math.toDegrees(part.zRot)));
        p.add("scale", vec(part.xScale, part.yScale, part.zScale));
        p.addProperty("visible", part.visible);
        return p;
    }

    private static final List<Direction> FACE_ORDER = List.of(
            Direction.DOWN, Direction.UP, Direction.WEST, Direction.NORTH, Direction.EAST, Direction.SOUTH);

    @SuppressWarnings("unchecked")
    private static List<CubeDefinition> cubeDefs(PartDefinition def) {
        return (List<CubeDefinition>) get(def, "cubes");
    }

    private static JsonObject cubeJson(ModelPart.Cube cube, CubeDefinition def, int texW, int texH) {
        JsonObject o = new JsonObject();
        Vector3fc origin = (Vector3fc) get(def, "origin");
        Vector3fc dims = (Vector3fc) get(def, "dimensions");
        CubeDeformation grow = (CubeDeformation) get(def, "grow");
        UVPair texCoord = (UVPair) get(def, "texCoord");
        UVPair texScale = (UVPair) get(def, "texScale");
        @SuppressWarnings("unchecked")
        Set<Direction> visible = (Set<Direction>) get(def, "visibleFaces");
        o.add("originPx", vec(origin));
        o.add("sizePx", vec(dims));
        o.add("inflatePx", vec((Float) get(grow, "growX"), (Float) get(grow, "growY"), (Float) get(grow, "growZ")));
        o.addProperty("mirror", (Boolean) get(def, "mirror"));
        o.add("texOffs", vec((Float) get(texCoord, "u"), (Float) get(texCoord, "v"), 0.0F));
        o.add("texScale", vec((Float) get(texScale, "u"), (Float) get(texScale, "v"), 0.0F));
        JsonArray bounds = new JsonArray();
        bounds.add(vec(cube.minX, cube.minY, cube.minZ));
        bounds.add(vec(cube.maxX, cube.maxY, cube.maxZ));
        o.add("boundsPx", bounds);

        // MC builds polygons in the fixed order DOWN,UP,WEST,NORTH,EAST,SOUTH for the visible set.
        List<Direction> order = new ArrayList<>();
        for (Direction d : FACE_ORDER) {
            if (visible.contains(d)) {
                order.add(d);
            }
        }
        JsonObject faces = new JsonObject();
        JsonArray quads = new JsonArray();
        for (int i = 0; i < cube.polygons.length; i++) {
            ModelPart.Polygon poly = cube.polygons[i];
            Direction dir = i < order.size() ? order.get(i) : null;
            String name = dir == null ? "face" + i : dir.getName();
            ModelPart.Vertex[] vs = poly.vertices();
            float minU = Float.MAX_VALUE, minV = Float.MAX_VALUE, maxU = -Float.MAX_VALUE, maxV = -Float.MAX_VALUE;
            JsonArray corners = new JsonArray();
            for (ModelPart.Vertex v : vs) {
                minU = Math.min(minU, v.u());
                maxU = Math.max(maxU, v.u());
                minV = Math.min(minV, v.v());
                maxV = Math.max(maxV, v.v());
                JsonObject c = new JsonObject();
                c.add("posPx", vec(v.x(), v.y(), v.z()));
                c.add("posBlock", vec(v.worldX(), v.worldY(), v.worldZ()));
                c.add("uv", floats(v.u(), v.v()));
                corners.add(c);
            }
            JsonObject f = new JsonObject();
            if (dir != null) {
                f.addProperty("direction", dir.getName());
            }
            JsonArray uvRect = new JsonArray(4);
            uvRect.add(round(minU * texW));
            uvRect.add(round(minV * texH));
            uvRect.add(round((maxU - minU) * texW));
            uvRect.add(round((maxV - minV) * texH));
            f.add("uvRectPx", uvRect);
            f.add("uvNormalized", floats(minU, minV, maxU, maxV));
            f.add("normal", vec(poly.normal()));
            f.add("corners", corners);
            faces.add(name, f);

            JsonObject q = new JsonObject();
            q.addProperty("face", name);
            q.add("normal", vec(poly.normal()));
            q.add("createdFromCubeIndex", new com.google.gson.JsonPrimitive(i));
            q.add("corners", corners.deepCopy());
            quads.add(q);
        }
        o.add("visibleFaces", strings(order.stream().map(Direction::getName).toList()));
        o.add("faces", faces);
        o.add("polygons", quads);
        return o;
    }

    private static JsonObject partJson(String name, String path, ModelPart part, PartDefinition def, int texW, int texH) {
        JsonObject o = new JsonObject();
        o.addProperty("name", name);
        o.addProperty("path", path);
        o.add("pose", poseJson(part));
        JsonArray cubes = new JsonArray();
        List<CubeDefinition> defs = def == null ? List.of() : cubeDefs(def);
        List<ModelPart.Cube> cubesList = partCubes(part);
        for (int i = 0; i < cubesList.size(); i++) {
            CubeDefinition cd = i < defs.size() ? defs.get(i) : null;
            if (cd == null) {
                continue;
            }
            cubes.add(cubeJson(cubesList.get(i), cd, texW, texH));
        }
        o.add("cubes", cubes);
        JsonObject children = new JsonObject();
        Map<String, ModelPart> kids = partChildren(part);
        List<String> names = new ArrayList<>(kids.keySet());
        names.sort(String::compareTo);
        for (String child : names) {
            @SuppressWarnings("unchecked")
            PartDefinition childDef = def == null ? null : ((Map<String, PartDefinition>) get(def, "children")).get(child);
            children.add(child, partJson(child, path + "/" + child, kids.get(child), childDef, texW, texH));
        }
        o.add("children", children);
        return o;
    }

    @SuppressWarnings("unchecked")
    private static JsonObject modelJson(LayerDefinition layer) {
        ModelPart root = layer.bakeRoot();
        MeshDefinition mesh = (MeshDefinition) get(layer, "mesh");
        MaterialDefinition material = (MaterialDefinition) get(layer, "material");
        int texW = (Integer) get(material, "xTexSize");
        int texH = (Integer) get(material, "yTexSize");
        PartDefinition rootDef = (PartDefinition) get(mesh, "root");
        JsonObject o = new JsonObject();
        o.add("textureSize", ints(texW, texH));
        o.add("root", partJson("root", "root", root, rootDef, texW, texH));
        return o;
    }

    private static int countCubes(JsonObject part) {
        int n = part.getAsJsonArray("cubes").size();
        for (Map.Entry<String, JsonElement> e : part.getAsJsonObject("children").entrySet()) {
            n += countCubes(e.getValue().getAsJsonObject());
        }
        return n;
    }

    private static int countParts(JsonObject part) {
        int n = 1;
        for (Map.Entry<String, JsonElement> e : part.getAsJsonObject("children").entrySet()) {
            n += countParts(e.getValue().getAsJsonObject());
        }
        return n;
    }

    // ------------------------------------------------------- model instances
    private static ModelLayerLocation layerField(String name) {
        try {
            return (ModelLayerLocation) ModelLayers.class.getField(name).get(null);
        } catch (ReflectiveOperationException e) {
            throw new RuntimeException("No ModelLayers." + name, e);
        }
    }

    private static LayerDefinition layerDef(Map<ModelLayerLocation, LayerDefinition> roots, String field) {
        ModelLayerLocation loc = layerField(field);
        LayerDefinition def = roots.get(loc);
        if (def == null) {
            throw new IllegalStateException("Missing layer " + field + " -> " + layerId(loc));
        }
        return def;
    }

    private static JsonObject dumpLayerNamed(Map<ModelLayerLocation, LayerDefinition> roots, String field) {
        ModelLayerLocation loc = layerField(field);
        return modelJson(roots.get(loc));
    }

    /** apply model setupAnim(static state) then dump */
    private static JsonObject dumpModelWithAnim(Map<ModelLayerLocation, LayerDefinition> roots, String field, java.util.function.Function<ModelPart, Model<?>> constructor, Object state) {
        LayerDefinition layer = layerDef(roots, field);
        ModelPart root = layer.bakeRoot();
        Model<?> model = constructor.apply(root);
        @SuppressWarnings("unchecked")
        Model<Object> m = (Model<Object>) model;
        m.setupAnim(state);
        MeshDefinition mesh = (MeshDefinition) get(layer, "mesh");
        MaterialDefinition material = (MaterialDefinition) get(layer, "material");
        int texW = (Integer) get(material, "xTexSize");
        int texH = (Integer) get(material, "yTexSize");
        PartDefinition rootDef = (PartDefinition) get(mesh, "root");
        JsonObject o = new JsonObject();
        o.addProperty("layer", layerId(layerField(field)));
        o.add("textureSize", ints(texW, texH));
        o.add("root", partJson("root", "root", root, rootDef, texW, texH));
        return o;
    }

    private static JsonObject dumpLayerRaw(Map<ModelLayerLocation, LayerDefinition> roots, String field) {
        LayerDefinition layer = layerDef(roots, field);
        ModelPart root = layer.bakeRoot();
        MeshDefinition mesh = (MeshDefinition) get(layer, "mesh");
        MaterialDefinition material = (MaterialDefinition) get(layer, "material");
        int texW = (Integer) get(material, "xTexSize");
        int texH = (Integer) get(material, "yTexSize");
        PartDefinition rootDef = (PartDefinition) get(mesh, "root");
        JsonObject o = new JsonObject();
        o.addProperty("layer", layerId(layerField(field)));
        o.add("textureSize", ints(texW, texH));
        o.add("root", partJson("root", "root", root, rootDef, texW, texH));
        return o;
    }

    // --------------------------------------------------- item json / walker
    private static JsonObject readJsonFile(Path p) {
        try (Reader r = Files.newBufferedReader(p, StandardCharsets.UTF_8)) {
            return JsonParser.parseReader(r).getAsJsonObject();
        } catch (Exception e) {
            throw new RuntimeException("Cannot read " + p, e);
        }
    }

    private static String idPath(String id) {
        int i = id.indexOf(':');
        return i < 0 ? id : id.substring(i + 1);
    }

    private static String idNamespace(String id) {
        int i = id.indexOf(':');
        return i < 0 ? "minecraft" : id.substring(0, i);
    }

    /** Resolve a model id to its json, following parents for display + gui_light. */
    private static JsonObject resolveModelProperties(String modelId) {
        JsonObject result = new JsonObject();
        result.addProperty("model", modelId);
        String ns = idNamespace(modelId);
        String current = modelId;
        JsonObject display = null;
        String guiLight = null;
        String source = null;
        List<String> chain = new ArrayList<>();
        while (current != null) {
            chain.add(current);
            String path = "assets/" + ns + "/models/" + idPath(current) + ".json";
            String raw = readEntry(path);
            if (raw == null) {
                result.addProperty("missing", path);
                break;
            }
            JsonObject o = JsonParser.parseString(raw).getAsJsonObject();
            if (display == null && o.has("display")) {
                display = o.getAsJsonObject("display");
                source = current;
            }
            if (guiLight == null && o.has("gui_light")) {
                guiLight = o.get("gui_light").getAsString();
                if (source == null) {
                    source = current;
                }
            }
            current = o.has("parent") ? o.get("parent").getAsString() : null;
        }
        JsonArray chainJson = new JsonArray();
        chain.forEach(chainJson::add);
        result.add("parentChain", chainJson);
        result.addProperty("guiLight", guiLight == null ? "side" : guiLight);
        result.addProperty("usesBlockLight", !"front".equals(guiLight == null ? "side" : guiLight));
        result.add("display", display == null ? new JsonObject() : display);
        result.addProperty("transformSource", source);
        return result;
    }

    private static final class GuiTransform {
        final Vector3f rotation = new Vector3f();
        final Vector3f translation = new Vector3f();
        final Vector3f scale = new Vector3f(1, 1, 1);
        boolean present;

        Matrix4f toMatrix() {
            Matrix4f m = new Matrix4f();
            if (!present) {
                m.translation(-0.5F, -0.5F, -0.5F);
                return m;
            }
            m.translation(translation.x, translation.y, translation.z);
            m.rotate(new Quaternionf().rotationXYZ(
                    rotation.x * (float) (Math.PI / 180.0),
                    rotation.y * (float) (Math.PI / 180.0),
                    rotation.z * (float) (Math.PI / 180.0)));
            m.scale(scale.x, scale.y, scale.z);
            m.translate(-0.5F, -0.5F, -0.5F);
            return m;
        }

        JsonObject json() {
            JsonObject o = new JsonObject();
            o.addProperty("present", present);
            o.add("rotationDeg", vec(rotation));
            o.add("translationBlock", vec(translation));
            o.addProperty("translationRaw", true);
            o.add("scale", vec(scale));
            o.add("matrix", matrix(toMatrix()));
            return o;
        }
    }

    private static GuiTransform parseGuiTransform(JsonObject display) {
        GuiTransform t = new GuiTransform();
        if (display == null || !display.has("gui")) {
            return t;
        }
        JsonObject gui = display.getAsJsonObject("gui");
        t.present = true;
        readVec(gui, "rotation", t.rotation);
        readVec(gui, "translation", t.translation);
        readVec(gui, "scale", t.scale);
        // ItemTransform.Deserializer: translation * 0.0625, clamped to [-5,5]; scale clamped [-4,4]
        t.translation.mul(0.0625F);
        t.translation.set(clamp(t.translation.x, -5, 5), clamp(t.translation.y, -5, 5), clamp(t.translation.z, -5, 5));
        t.scale.set(clamp(t.scale.x, -4, 4), clamp(t.scale.y, -4, 4), clamp(t.scale.z, -4, 4));
        return t;
    }

    private static float clamp(float v, float a, float b) {
        return Math.max(a, Math.min(b, v));
    }

    private static void readVec(JsonObject o, String key, Vector3f out) {
        if (!o.has(key)) {
            return;
        }
        JsonArray a = o.getAsJsonArray(key);
        out.set(a.get(0).getAsFloat(), a.get(1).getAsFloat(), a.get(2).getAsFloat());
    }

    private static Matrix4f parseTransformationMatrix(JsonObject node) {
        if (node == null || !node.has("transformation")) {
            return null;
        }
        JsonElement tr = node.get("transformation");
        Optional<Transformation> parsed = Transformation.EXTENDED_CODEC.parse(JsonOps.INSTANCE, tr).result();
        if (parsed.isEmpty()) {
            throw new IllegalStateException("Cannot parse transformation: " + tr);
        }
        return parsed.get().getMatrixCopy();
    }

    private static JsonObject transformationJson(JsonObject node) {
        if (node == null || !node.has("transformation")) {
            return null;
        }
        JsonElement tr = node.get("transformation");
        Optional<Transformation> parsed = Transformation.EXTENDED_CODEC.parse(JsonOps.INSTANCE, tr).result();
        if (parsed.isEmpty()) {
            return null;
        }
        Transformation t = parsed.get();
        JsonObject o = new JsonObject();
        o.add("raw", tr.deepCopy());
        o.add("translation", vec(t.translation()));
        o.add("leftRotation", floats(t.leftRotation().x(), t.leftRotation().y(), t.leftRotation().z(), t.leftRotation().w()));
        o.add("scale", vec(t.scale()));
        o.add("rightRotation", floats(t.rightRotation().x(), t.rightRotation().y(), t.rightRotation().z(), t.rightRotation().w()));
        o.add("matrix", matrix(t.getMatrixCopy()));
        return o;
    }

    private static final class Variant {
        String label = "always";
        String specialType;      // e.g. minecraft:banner
        JsonObject params;       // special model json ("model" object)
        JsonElement rawTransformation;
        String base;             // base model id
        Matrix4f jsonMatrix;     // composed parent * own
        JsonObject jsonMatrixJson = new JsonObject();
        JsonArray notes = new JsonArray();
        String leaf = "special";  // special | model2d | unknown
        String model2dId;
    }

    private static final class ItemResult {
        String id;
        JsonObject properties = new JsonObject();
        List<Variant> variants = new ArrayList<>();
        JsonObject baseGuiTransform;
        Matrix4f baseGuiMatrix;
        String guiLight;
        boolean oversizedInGui;
        double swapAnimationScale = 1.0;
        JsonArray warnings = new JsonArray();
    }

    private static ItemResult walkItem(String id, JsonObject root) {
        ItemResult result = new ItemResult();
        result.id = id;
        if (root.has("oversized_in_gui")) {
            result.oversizedInGui = root.get("oversized_in_gui").getAsBoolean();
        }
        if (root.has("swap_animation_scale")) {
            result.swapAnimationScale = root.get("swap_animation_scale").getAsDouble();
        }
        if (!root.has("model")) {
            result.warnings.add("no model");
            return result;
        }
        JsonObject model = root.getAsJsonObject("model");
        walk(model, new Matrix4f(), result, "always", new HashSet<>());
        return result;
    }

    private static boolean isGuiCase(JsonElement when) {
        if (when.isJsonPrimitive()) {
            return "gui".equals(when.getAsString());
        }
        for (JsonElement e : when.getAsJsonArray()) {
            if ("gui".equals(e.getAsString())) {
                return true;
            }
        }
        return false;
    }

    private static void walk(JsonObject node, Matrix4f parent, ItemResult result, String label, Set<String> stack) {
        String type = node.has("type") ? node.get("type").getAsString() : "?";
        Matrix4f own = parseTransformationMatrix(node);
        Matrix4f base = own == null ? new Matrix4f(parent) : new Matrix4f(parent).mul(own);
        switch (type) {
            case "minecraft:special" -> addSpecial(node, base, result, label);
            case "minecraft:model" -> add2d(node.get("model").getAsString(), result, label + " (2D model)");
            case "minecraft:select", "minecraft:range_dispatch" -> {
                String property = node.has("property") ? node.get("property").getAsString() : "?";
                JsonObject fallback = node.has("fallback") ? node.getAsJsonObject("fallback") : null;
                if ("minecraft:display_context".equals(property) || "minecraft:trim_material".equals(property)) {
                    JsonObject chosen = fallback;
                    if (node.has("cases")) {
                        for (JsonElement ce : node.getAsJsonArray("cases")) {
                            JsonObject c = ce.getAsJsonObject();
                            if ("minecraft:display_context".equals(property) && c.has("when") && isGuiCase(c.get("when"))) {
                                chosen = c.getAsJsonObject("model");
                                break;
                            }
                        }
                    }
                    if (chosen != null) {
                        walk(chosen, base, result, label, stack);
                    } else {
                        result.warnings.add("display_context select has no gui case/fallback");
                    }
                } else if ("minecraft:local_time".equals(property)) {
                    if (node.has("cases")) {
                        for (JsonElement ce : node.getAsJsonArray("cases")) {
                            JsonObject c = ce.getAsJsonObject();
                            String when = c.get("when").isJsonArray()
                                    ? c.getAsJsonArray("when").toString()
                                    : c.get("when").getAsString();
                            walk(c.getAsJsonObject("model"), base, result, "local_time=" + when, stack);
                        }
                    }
                    if (fallback != null) {
                        walk(fallback, base, result, "local_time=default", stack);
                    }
                } else if ("minecraft:block_state".equals(property)) {
                    if (node.has("cases")) {
                        for (JsonElement ce : node.getAsJsonArray("cases")) {
                            JsonObject c = ce.getAsJsonObject();
                            walk(c.getAsJsonObject("model"), base, result, "block_state=" + c.get("when").getAsString(), stack);
                        }
                    }
                    if (fallback != null) {
                        walk(fallback, base, result, "block_state=default", stack);
                    }
                } else {
                    result.warnings.add("unhandled select property " + property);
                    if (fallback != null) {
                        walk(fallback, base, result, label, stack);
                    }
                }
            }
            case "minecraft:condition" -> {
                String property = node.has("property") ? node.get("property").getAsString() : "?";
                if ("minecraft:using_item".equals(property)) {
                    // GUI icon: not "using" -> on_false
                    if (node.has("on_false")) {
                        walk(node.getAsJsonObject("on_false"), base, result, label, stack);
                    }
                } else {
                    result.warnings.add("condition " + property + " resolved as false");
                    if (node.has("on_false")) {
                        walk(node.getAsJsonObject("on_false"), base, result, label, stack);
                    }
                }
            }
            case "minecraft:composite" -> {
                int i = 0;
                for (JsonElement e : node.getAsJsonArray("models")) {
                    walk(e.getAsJsonObject(), base, result, label + "/composite" + i++, stack);
                }
            }
            default -> result.warnings.add("unhandled model type " + type);
        }
    }

    private static void add2d(String modelId, ItemResult result, String label) {
        Variant v = new Variant();
        v.label = label;
        v.leaf = "model2d";
        v.model2dId = modelId;
        result.variants.add(v);
    }

    private static void addSpecial(JsonObject node, Matrix4f matrix, ItemResult result, String label) {
        Variant v = new Variant();
        v.label = label;
        v.specialType = node.get("model").getAsJsonObject().get("type").getAsString();
        v.params = node.getAsJsonObject("model");
        v.rawTransformation = node.has("transformation") ? node.get("transformation") : null;
        v.base = node.has("base") ? node.get("base").getAsString() : null;
        v.jsonMatrix = matrix;
        JsonObject mj = new JsonObject();
        mj.add("matrix", matrix(matrix));
        v.jsonMatrixJson = mj;
        result.variants.add(v);
    }

    // ---------------------------------------------------- special type specs
    private static final class TypeSpec {
        String name;                     // key in JSON "types"
        String specialId;                // minecraft:xxx
        String renderer;
        String delegate;
        String note;
        JsonObject models = new JsonObject();   // modelName -> model dump
        String defaultModel;
        JsonObject extra = new JsonObject();
        List<String> modelFields = new ArrayList<>(); // ModelLayers fields dumped
    }

    private static final Map<String, TypeSpec> TYPES = new LinkedHashMap<>();

    private static DyeColor dyeColor(String name) {
        for (DyeColor c : DyeColor.values()) {
            if (c.getName().equals(name)) {
                return c;
            }
        }
        return null;
    }

    private static JsonObject colorJson(DyeColor c) {
        JsonObject o = new JsonObject();
        o.addProperty("id", c.getId());
        o.addProperty("name", c.getName());
        int argb = c.getTextureDiffuseColor();
        o.addProperty("diffuseColor", String.format(Locale.ROOT, "#%08X", argb));
        o.add("diffuseRgb", ints((argb >> 16) & 0xFF, (argb >> 8) & 0xFF, argb & 0xFF));
        return o;
    }

    private static void buildTypes(Map<ModelLayerLocation, LayerDefinition> roots) {
        // ---------------- banner ----------------
        TypeSpec banner = new TypeSpec();
        banner.name = "banner";
        banner.specialId = "minecraft:banner";
        banner.renderer = "net.minecraft.client.renderer.special.BannerSpecialRenderer";
        banner.delegate = "net.minecraft.client.renderer.blockentity.BannerRenderer#submitSpecial";
        banner.note = "GUI: attachment=GROUND (default), phase=0 -> flag static. Base color tints pattern sprites; "
                + "the first pattern layer uses sprite 'entity/banner/base' (solid white flag) tinted with baseColor.";
        banner.models.add("body_standing", dumpLayerRaw(roots, "STANDING_BANNER"));
        banner.models.add("flag_standing", dumpModelWithAnim(roots, "STANDING_BANNER_FLAG", BannerFlagModel::new, 0.0F));
        banner.models.add("body_wall", dumpLayerRaw(roots, "WALL_BANNER"));
        banner.models.add("flag_wall", dumpModelWithAnim(roots, "WALL_BANNER_FLAG", BannerFlagModel::new, 0.0F));
        banner.defaultModel = "body_standing+flag_standing";
        TYPES.put("banner", banner);

        // ---------------- shulker_box ----------------
        TypeSpec shulker = new TypeSpec();
        shulker.name = "shulker_box";
        shulker.specialId = "minecraft:shulker_box";
        shulker.renderer = "net.minecraft.client.renderer.special.ShulkerBoxSpecialRenderer";
        shulker.delegate = "net.minecraft.client.renderer.blockentity.ShulkerBoxRenderer#submit";
        shulker.note = "GUI: openness=0. Lid part pose stays at initial (pos y=24px, yRot=0). "
                + "State formula: lid.setPos(0, 24 - progress*8, 0); lid.yRot = 270deg*progress (radians).";
        shulker.models.add("box", dumpLayerRaw(roots, "SHULKER_BOX"));
        shulker.defaultModel = "box";
        JsonObject textureRule = new JsonObject();
        textureRule.addProperty("rule", "special model json 'texture' id -> Sheets.SHULKER_MAPPER (atlas textures/atlas/shulker_boxes.png, prefix entity/shulker/)");
        shulker.extra.add("textureSelection", textureRule);
        TYPES.put("shulker_box", shulker);

        // ---------------- chest ----------------
        TypeSpec chest = new TypeSpec();
        chest.name = "chest";
        chest.specialId = "minecraft:chest";
        chest.renderer = "net.minecraft.client.renderer.special.ChestSpecialRenderer";
        chest.delegate = "net.minecraft.client.renderer.blockentity.ChestRenderer#submit (block entity path)";
        chest.note = "GUI: openness=0 (lid closed, lid.xRot=0). The GUI path never applies the world facing transform; "
                + "only the item-model transforms rotate the icon.";
        chest.models.add("single", dumpModelWithAnim(roots, "CHEST", ChestModel::new, 0.0F));
        chest.models.add("left", dumpModelWithAnim(roots, "DOUBLE_CHEST_LEFT", ChestModel::new, 0.0F));
        chest.models.add("right", dumpModelWithAnim(roots, "DOUBLE_CHEST_RIGHT", ChestModel::new, 0.0F));
        chest.defaultModel = "single";
        JsonObject chestMat = new JsonObject();
        for (Map.Entry<String, String> e : Map.of(
                "REGULAR", "Sheets.CHEST_REGULAR", "TRAPPED", "Sheets.CHEST_TRAPPED",
                "CHRISTMAS", "Sheets.CHEST_CHRISTMAS", "ENDER", "Sheets.ENDER_CHEST_LOCATION").entrySet()) {
            chestMat.addProperty(e.getKey(), e.getValue());
        }
        chest.extra.add("materials", chestMat);
        TYPES.put("chest", chest);

        // ---------------- head / player_head ----------------
        TypeSpec head = new TypeSpec();
        head.name = "head";
        head.specialId = "minecraft:head";
        head.renderer = "net.minecraft.client.renderer.special.SkullSpecialRenderer";
        head.delegate = "net.minecraft.client.renderer.blockentity.SkullBlockRenderer#submitSkull";
        head.note = "GUI: animation=0 (from item json; default 0) -> SkullModelBase.State{animationPos=0,yRot=0,xRot=0}. "
                + "Dragon jaw: xRot=(sin(0*pi*0.2)+1)*0.2=0.2rad. Piglin ears: zRot=+-0.7rad.";
        head.models.add("skeleton", dumpModelWithAnim(roots, "SKELETON_SKULL", SkullModel::new, new SkullModelBase.State()));
        head.models.add("wither_skeleton", dumpModelWithAnim(roots, "WITHER_SKELETON_SKULL", SkullModel::new, new SkullModelBase.State()));
        head.models.add("zombie", dumpModelWithAnim(roots, "ZOMBIE_HEAD", SkullModel::new, new SkullModelBase.State()));
        head.models.add("creeper", dumpModelWithAnim(roots, "CREEPER_HEAD", SkullModel::new, new SkullModelBase.State()));
        head.models.add("dragon", dumpModelWithAnim(roots, "DRAGON_SKULL", DragonHeadModel::new, new SkullModelBase.State()));
        head.models.add("piglin", dumpModelWithAnim(roots, "PIGLIN_HEAD", PiglinHeadModel::new, new SkullModelBase.State()));
        head.defaultModel = "skeleton";
        TYPES.put("head", head);

        TypeSpec playerHead = new TypeSpec();
        playerHead.name = "player_head";
        playerHead.specialId = "minecraft:player_head";
        playerHead.renderer = "net.minecraft.client.renderer.special.PlayerHeadSpecialRenderer";
        playerHead.delegate = "net.minecraft.client.renderer.blockentity.SkullBlockRenderer#submitSkull";
        playerHead.note = "GUI: animation=0. Texture = skin render info of stack PROFILE, default skin otherwise.";
        playerHead.models.add("head", dumpModelWithAnim(roots, "PLAYER_HEAD", SkullModel::new, new SkullModelBase.State()));
        playerHead.defaultModel = "head";
        TYPES.put("player_head", playerHead);

        // ---------------- conduit ----------------
        TypeSpec conduit = new TypeSpec();
        conduit.name = "conduit";
        conduit.specialId = "minecraft:conduit";
        conduit.renderer = "net.minecraft.client.renderer.special.ConduitSpecialRenderer";
        conduit.delegate = "net.minecraft.client.renderer.blockentity.ConduitRenderer (shell only)";
        conduit.note = "GUI renders ONLY ModelLayers.CONDUIT_SHELL (6x6x6 cube centered at origin), texture entity/conduit/base.png. "
                + "The 0.5,0.5,0.5 offset comes from the item json transformation, not from the renderer.";
        conduit.models.add("shell", dumpLayerRaw(roots, "CONDUIT_SHELL"));
        conduit.defaultModel = "shell";
        TYPES.put("conduit", conduit);

        // ---------------- decorated_pot ----------------
        TypeSpec pot = new TypeSpec();
        pot.name = "decorated_pot";
        pot.specialId = "minecraft:decorated_pot";
        pot.renderer = "net.minecraft.client.renderer.special.DecoratedPotSpecialRenderer";
        pot.delegate = "net.minecraft.client.renderer.blockentity.DecoratedPotRenderer#submit";
        pot.note = "GUI: no facing transform. neck/top/bottom use entity/decorated_pot/decorated_pot_base.png; "
                + "each of front/back/left/right uses the blank side texture or the pattern texture of the corresponding "
                + "sherd (decorations from POT_DECORATIONS component; empty for a plain pot item).";
        pot.models.add("base", dumpLayerRaw(roots, "DECORATED_POT_BASE"));
        pot.models.add("sides", dumpLayerRaw(roots, "DECORATED_POT_SIDES"));
        pot.defaultModel = "base+sides";
        TYPES.put("decorated_pot", pot);

        // ---------------- shield ----------------
        TypeSpec shield = new TypeSpec();
        shield.name = "shield";
        shield.specialId = "minecraft:shield";
        shield.renderer = "net.minecraft.client.renderer.special.ShieldSpecialRenderer";
        shield.delegate = "net.minecraft.client.renderer.blockentity.BannerRenderer#submitPatterns";
        shield.note = "GUI: a plain shield has no BASE_COLOR / BANNER_PATTERNS -> only SHIELD_BASE_NO_PATTERN sprite is drawn "
                + "(untinted). With patterns: base sprite SHIELD_BASE, then pattern base 'entity/shield/base' tinted, then pattern layers.";
        shield.models.add("shield", dumpLayerWithCtor(roots, "SHIELD", ShieldModel::new));
        shield.defaultModel = "shield";
        TYPES.put("shield", shield);

        // ---------------- trident ----------------
        TypeSpec trident = new TypeSpec();
        trident.name = "trident";
        trident.specialId = "minecraft:trident";
        trident.renderer = "net.minecraft.client.renderer.special.TridentSpecialRenderer";
        trident.delegate = "net.minecraft.client.model.object.projectile.TridentModel";
        trident.note = "NOT used in GUI for the vanilla trident item: item json select(display_context) maps gui -> 2D model "
                + "minecraft:item/trident. 3D special is used for other display contexts (hand/ground...).";
        trident.models.add("trident", dumpLayerWithCtor(roots, "TRIDENT", TridentModel::new));
        trident.defaultModel = "trident";
        TYPES.put("trident", trident);

        // ---------------- bell ----------------
        TypeSpec bell = new TypeSpec();
        bell.name = "bell";
        bell.specialId = "minecraft:bell";
        bell.renderer = "net.minecraft.client.renderer.special.BellSpecialRenderer";
        bell.delegate = "net.minecraft.client.renderer.blockentity.BellRenderer";
        bell.note = "Registered special type but no vanilla item model uses it (bell item uses 2D item/bell model).";
        bell.models.add("bell", dumpModelWithAnim(roots, "BELL", BellModel::new, new BellModel.State(0.0F, null)));
        bell.defaultModel = "bell";
        TYPES.put("bell", bell);

        // ---------------- book ----------------
        TypeSpec book = new TypeSpec();
        book.name = "book";
        book.specialId = "minecraft:book";
        book.renderer = "net.minecraft.client.renderer.special.BookSpecialRenderer";
        book.delegate = "net.minecraft.client.renderer.blockentity.EnchantTableRenderer";
        book.note = "Registered special type but unused by vanilla item models in 26.3. Model json requires "
                + "open_angle/page1/page2 (open_angle in degrees); state = BookModel.State(openAngle radians, page1, page2). "
                + "This dump uses state(0,0,0) for the raw pose.";
        book.models.add("book", dumpModelWithAnim(roots, "BOOK", BookModel::new, new BookModel.State(0.0F, 0.0F, 0.0F)));
        book.defaultModel = "book";
        TYPES.put("book", book);

        // ---------------- copper_golem_statue ----------------
        TypeSpec statue = new TypeSpec();
        statue.name = "copper_golem_statue";
        statue.specialId = "minecraft:copper_golem_statue";
        statue.renderer = "net.minecraft.client.renderer.special.CopperGolemStatueSpecialRenderer";
        statue.delegate = "net.minecraft.client.model.object.statue.CopperGolemStatueModel";
        statue.note = "GUI: model pose selected by the item's block-state component (default STANDING). setupAnim(Unit) sets "
                + "root.zRot = PI (model is authored upside down) -> already baked into the dumped root pose. "
                + "Texture is the explicit Identifier from the item json (per oxidation).";
        statue.models.add("standing", dumpModelWithAnim(roots, "COPPER_GOLEM", CopperGolemStatueModel::new, Unit.INSTANCE));
        statue.models.add("sitting", dumpModelWithAnim(roots, "COPPER_GOLEM_SITTING", CopperGolemStatueModel::new, Unit.INSTANCE));
        statue.models.add("running", dumpModelWithAnim(roots, "COPPER_GOLEM_RUNNING", CopperGolemStatueModel::new, Unit.INSTANCE));
        statue.models.add("star", dumpModelWithAnim(roots, "COPPER_GOLEM_STAR", CopperGolemStatueModel::new, Unit.INSTANCE));
        statue.defaultModel = "standing";
        TYPES.put("copper_golem_statue", statue);

        // ---------------- end_cube (registered, no geometry) ----------------
        TypeSpec endCube = new TypeSpec();
        endCube.name = "end_cube";
        endCube.specialId = "minecraft:end_cube";
        endCube.renderer = "net.minecraft.client.renderer.special.EndCubeSpecialRenderer";
        endCube.delegate = "net.minecraft.client.renderer.blockentity.AbstractEndPortalRenderer#submitSpecial";
        endCube.note = "Registered special type but unused by vanilla item models in 26.3. Not a baked cube model: it draws a "
                + "hard-coded unit cube with the end-portal / end-gateway shader and animated texture. No static geometry dump.";
        endCube.defaultModel = "";
        TYPES.put("end_cube", endCube);
    }

    private static JsonObject dumpLayerWithCtor(Map<ModelLayerLocation, LayerDefinition> roots, String field,
                                                java.util.function.Function<ModelPart, Model<?>> ctor) {
        return dumpModelWithAnim(roots, field, ctor, Unit.INSTANCE);
    }

    // ------------------------------------------------------------- textures
    private static void addBannerPatterns(JsonObject types) {
        JsonObject patterns = new JsonObject();
        List<String> ids = new ArrayList<>();
        // banner pattern registry entries carry "asset_id"
        List<String> names = new ArrayList<>();
        JAR.stream().map(ZipEntry::getName)
                .filter(n -> n.startsWith("data/minecraft/banner_pattern/") && n.endsWith(".json"))
                .forEach(n -> names.add(n));
        names.sort(String::compareTo);
        for (String n : names) {
            String raw = readEntry(n);
            if (raw == null) {
                continue;
            }
            JsonObject o = JsonParser.parseString(raw).getAsJsonObject();
            String asset = o.has("asset_id") ? o.get("asset_id").getAsString() : null;
            if (asset == null) {
                continue;
            }
            String path = idPath(asset);
            JsonObject p = new JsonObject();
            p.addProperty("assetId", asset);
            p.add("bannerSprite", spriteJson("minecraft:textures/atlas/banner_patterns.png", "entity/banner/" + path));
            p.add("shieldSprite", spriteJson("minecraft:textures/atlas/shield_patterns.png", "entity/shield/" + path));
            patterns.add(path, p);
            ids.add(path);
        }
        types.getAsJsonObject("banner").getAsJsonObject("extra").add("patterns", patterns);
        // decorated pot patterns
        JsonObject potPatterns = new JsonObject();
        names.clear();
        JAR.stream().map(ZipEntry::getName)
                .filter(n -> n.startsWith("data/minecraft/decorated_pot_pattern/") && n.endsWith(".json"))
                .forEach(names::add);
        names.sort(String::compareTo);
        for (String n : names) {
            String raw = readEntry(n);
            if (raw == null) {
                continue;
            }
            JsonObject o = JsonParser.parseString(raw).getAsJsonObject();
            String asset = o.has("asset_id") ? o.get("asset_id").getAsString() : null;
            if (asset == null) {
                continue;
            }
            String path = idPath(asset);
            JsonObject p = new JsonObject();
            p.addProperty("assetId", asset);
            p.add("sprite", spriteJson("minecraft:textures/atlas/decorated_pot.png", "entity/decorated_pot/" + path));
            potPatterns.add(path, p);
        }
        types.getAsJsonObject("decorated_pot").getAsJsonObject("extra").add("patterns", potPatterns);
    }

    private static void addTexturesToTypes(JsonObject types) {
        // banner
        JsonObject banner = types.getAsJsonObject("banner");
        JsonObject bm = banner.getAsJsonObject("extra");
        bm.add("bodySprite", spriteJson(Sheets.BANNER_BASE));
        bm.add("patternBaseSprite", spriteJson(Sheets.BANNER_PATTERN_BASE));
        bm.add("colors", colorsJson());
        // shulker
        JsonObject shulker = types.getAsJsonObject("shulker_box").getAsJsonObject("extra");
        JsonObject shulkerMap = new JsonObject();
        for (DyeColor c : DyeColor.values()) {
            String sp = "entity/shulker/shulker_" + c.getName();
            shulkerMap.add(c.getName(), spriteJson("minecraft:textures/atlas/shulker_boxes.png", sp));
        }
        shulkerMap.add("default", spriteJson(Sheets.DEFAULT_SHULKER_TEXTURE_LOCATION));
        shulker.add("sprites", shulkerMap);
        // chest
        JsonObject chest = types.getAsJsonObject("chest").getAsJsonObject("extra");
        JsonObject chestSprites = new JsonObject();
        chestSprites.add("normal", multiblockJson(Sheets.CHEST_REGULAR));
        chestSprites.add("trapped", multiblockJson(Sheets.CHEST_TRAPPED));
        chestSprites.add("christmas", multiblockJson(Sheets.CHEST_CHRISTMAS));
        JsonObject copper = new JsonObject();
        copper.add("unaffected", multiblockJson(Sheets.CHEST_COPPER.unaffected()));
        copper.add("exposed", multiblockJson(Sheets.CHEST_COPPER.exposed()));
        copper.add("weathered", multiblockJson(Sheets.CHEST_COPPER.weathered()));
        copper.add("oxidized", multiblockJson(Sheets.CHEST_COPPER.oxidized()));
        chestSprites.add("copper", copper);
        chestSprites.add("ender", spriteJson(Sheets.ENDER_CHEST_LOCATION));
        chest.add("sprites", chestSprites);
        // head
        JsonObject head = types.getAsJsonObject("head").getAsJsonObject("extra");
        JsonObject skins = new JsonObject();
        try {
            @SuppressWarnings("unchecked")
            Map<Object, Identifier> skinByType = (Map<Object, Identifier>) staticField(
                    net.minecraft.client.renderer.blockentity.SkullBlockRenderer.class, "SKIN_BY_TYPE");
            for (Map.Entry<Object, Identifier> e : skinByType.entrySet()) {
                JsonObject t = new JsonObject();
                t.addProperty("kind", String.valueOf(e.getKey()));
                t.add("texture", textureJson(normalizeTextureFile(idPath(e.getValue().toString()))));
                skins.add(String.valueOf(e.getKey()).toLowerCase(Locale.ROOT), t);
            }
        } catch (Throwable t) {
            log("WARN cannot reflect SkullBlockRenderer.SKIN_BY_TYPE: " + t);
        }
        head.add("skins", skins);
        // player head default skin
        JsonObject playerHead = types.getAsJsonObject("player_head").getAsJsonObject("extra");
        try {
            Identifier def = net.minecraft.client.resources.DefaultPlayerSkin.getDefaultTexture();
            playerHead.add("defaultSkin", textureJson(normalizeTextureFile(idPath(def.toString()))));
        } catch (Throwable t) {
            log("WARN cannot resolve default player skin: " + t);
        }
        // conduit
        JsonObject conduit = types.getAsJsonObject("conduit").getAsJsonObject("extra");
        conduit.add("shellSprite", spriteJson("minecraft:textures/atlas/blocks.png", "entity/conduit/base"));
        // decorated pot
        JsonObject pot = types.getAsJsonObject("decorated_pot").getAsJsonObject("extra");
        pot.add("baseSprite", spriteJson(Sheets.DECORATED_POT_BASE));
        pot.add("sideSprite", spriteJson(Sheets.DECORATED_POT_SIDE));
        // shield
        JsonObject shield = types.getAsJsonObject("shield").getAsJsonObject("extra");
        shield.add("baseSprite", spriteJson(Sheets.SHIELD_BASE));
        shield.add("baseNoPatternSprite", spriteJson(Sheets.SHIELD_BASE_NO_PATTERN));
        shield.add("patternBaseSprite", spriteJson(Sheets.SHIELD_PATTERN_BASE));
        // trident
        JsonObject trident = types.getAsJsonObject("trident").getAsJsonObject("extra");
        trident.add("texture", textureJson(normalizeTextureFile(idPath(TridentModel.TEXTURE.toString()))));
        // bell
        JsonObject bell = types.getAsJsonObject("bell").getAsJsonObject("extra");
        bell.add("sprite", spriteJson("minecraft:textures/atlas/blocks.png", "entity/bell/bell_body"));
        // book
        JsonObject book = types.getAsJsonObject("book").getAsJsonObject("extra");
        book.add("sprite", spriteJson("minecraft:textures/atlas/blocks.png", "entity/enchantment/enchanting_table_book"));
    }

    private static JsonObject colorsJson() {
        JsonObject colors = new JsonObject();
        for (DyeColor c : DyeColor.values()) {
            colors.add(c.getName(), colorJson(c));
        }
        return colors;
    }

    private static JsonObject multiblockJson(net.minecraft.client.renderer.MultiblockChestResources<net.minecraft.client.resources.model.sprite.SpriteId> mb) {
        JsonObject o = new JsonObject();
        o.add("single", spriteJson(mb.single()));
        o.add("left", spriteJson(mb.left()));
        o.add("right", spriteJson(mb.right()));
        return o;
    }

    // --------------------------------------------------------------- lighting
    private static JsonObject lightingJson() {
        JsonObject out = new JsonObject();
        Vector3f d0 = new Vector3f(0.2F, 1.0F, -0.7F).normalize();
        Vector3f d1 = new Vector3f(-0.2F, 1.0F, 0.7F).normalize();

        Matrix4f flatPose = new Matrix4f().rotationY((float) (-Math.PI / 8)).rotateX((float) (Math.PI * 3.0 / 4.0));
        Matrix4f item3dPose = new Matrix4f()
                .scaling(1.0F, -1.0F, 1.0F)
                .rotateYXZ(1.0821041F, 3.2375858F, 0.0F)
                .rotateYXZ((float) (-Math.PI / 8), (float) (Math.PI * 3.0 / 4.0), 0.0F);

        JsonObject flat = new JsonObject();
        flat.add("light0", vec(flatPose.transformDirection(d0, new Vector3f())));
        flat.add("light1", vec(flatPose.transformDirection(d1, new Vector3f())));
        out.add("ITEMS_FLAT", flat);

        JsonObject threeD = new JsonObject();
        threeD.add("light0", vec(item3dPose.transformDirection(d0, new Vector3f())));
        threeD.add("light1", vec(item3dPose.transformDirection(d1, new Vector3f())));
        out.add("ITEMS_3D", threeD);

        out.addProperty("formula", "light = clamp01((max(0,dot(L0,N)) + max(0,dot(L1,N)))*0.6 + 0.4); N = normalize(inverseTranspose(iconMatrix3x3) * modelNormal)");
        out.addProperty("source", "assets/minecraft/shaders/include/light.glsl + com/mojang/blaze3d/platform/Lighting.java");
        out.addProperty("perFaceLightingPipelines", "ENTITY_CUTOUT, ENTITY_CUTOUT_Z_OFFSET, ENTITY_TRANSLUCENT: back faces use negated normal (PER_FACE_LIGHTING)");
        return out;
    }

    // -------------------------------------------------------------- extents
    private static void collectExtents(ModelPart part, List<Vector3f> out) {
        part.getExtentsForGui(new com.mojang.blaze3d.vertex.PoseStack(), v -> out.add(new Vector3f(v)));
    }

    private static final class Extents {
        List<Vector3f> points = new ArrayList<>();
        String note = "";
    }

    private static Extents extentsFor(String specialType, List<Variant> variants, Map<ModelLayerLocation, LayerDefinition> roots) {
        Extents ex = new Extents();
        // pick default variant (block_state=default, else first, else first non-2d)
        Variant v = null;
        for (Variant x : variants) {
            if (x.leaf.equals("special") && x.label.equals("block_state=default")) {
                v = x;
                break;
            }
        }
        if (v == null) {
            for (Variant x : variants) {
                if (x.leaf.equals("special")) {
                    v = x;
                    break;
                }
            }
        }
        if (v == null) {
            ex.note = "no special variant";
            return ex;
        }
        String modelName = "default";
        switch (specialType) {
            case "minecraft:banner" -> {
                ModelPart body = layerDef(roots, "STANDING_BANNER").bakeRoot();
                ModelPart flag = layerDef(roots, "STANDING_BANNER_FLAG").bakeRoot();
                new BannerFlagModel(flag).setupAnim(0.0F);
                collectExtents(body, ex.points);
                collectExtents(flag, ex.points);
                modelName = "body_standing+flag_standing";
            }
            case "minecraft:chest" -> {
                ModelPart root = layerDef(roots, "CHEST").bakeRoot();
                new ChestModel(root).setupAnim(0.0F);
                collectExtents(root, ex.points);
            }
            case "minecraft:shulker_box" -> collectExtents(layerDef(roots, "SHULKER_BOX").bakeRoot(), ex.points);
            case "minecraft:head" -> {
                String kind = v.params.has("kind") ? v.params.get("kind").getAsString() : "skeleton";
                ModelPart root = switch (kind) {
                    case "dragon" -> layerDef(roots, "DRAGON_SKULL").bakeRoot();
                    case "piglin" -> layerDef(roots, "PIGLIN_HEAD").bakeRoot();
                    case "wither_skeleton" -> layerDef(roots, "WITHER_SKELETON_SKULL").bakeRoot();
                    case "zombie" -> layerDef(roots, "ZOMBIE_HEAD").bakeRoot();
                    case "creeper" -> layerDef(roots, "CREEPER_HEAD").bakeRoot();
                    default -> layerDef(roots, "SKELETON_SKULL").bakeRoot();
                };
                switch (kind) {
                    case "dragon" -> new DragonHeadModel(root).setupAnim(new SkullModelBase.State());
                    case "piglin" -> new PiglinHeadModel(root).setupAnim(new SkullModelBase.State());
                    default -> new SkullModel(root).setupAnim(new SkullModelBase.State());
                }
                collectExtents(root, ex.points);
            }
            case "minecraft:player_head" -> {
                ModelPart root = layerDef(roots, "PLAYER_HEAD").bakeRoot();
                new SkullModel(root).setupAnim(new SkullModelBase.State());
                collectExtents(root, ex.points);
            }
            case "minecraft:conduit" -> collectExtents(layerDef(roots, "CONDUIT_SHELL").bakeRoot(), ex.points);
            case "minecraft:decorated_pot" -> {
                ModelPart base = layerDef(roots, "DECORATED_POT_BASE").bakeRoot();
                collectExtents(base.getChild("neck"), ex.points);
                collectExtents(base.getChild("top"), ex.points);
                collectExtents(base.getChild("bottom"), ex.points);
                ex.note = "getExtents() only includes neck/top/bottom (sides excluded by vanilla code)";
            }
            case "minecraft:shield" -> collectExtents(layerDef(roots, "SHIELD").bakeRoot(), ex.points);
            case "minecraft:trident" -> collectExtents(layerDef(roots, "TRIDENT").bakeRoot(), ex.points);
            case "minecraft:bell" -> {
                ModelPart root = layerDef(roots, "BELL").bakeRoot();
                new BellModel(root).setupAnim(new BellModel.State(0.0F, null));
                collectExtents(root, ex.points);
            }
            case "minecraft:book" -> {
                ModelPart root = layerDef(roots, "BOOK").bakeRoot();
                new BookModel(root).setupAnim(new BookModel.State(0.0F, 0.0F, 0.0F));
                collectExtents(root, ex.points);
            }
            case "minecraft:copper_golem_statue" -> {
                String pose = v.params.has("pose") ? v.params.get("pose").getAsString() : "standing";
                String f = switch (pose) {
                    case "sitting" -> "COPPER_GOLEM_SITTING";
                    case "running" -> "COPPER_GOLEM_RUNNING";
                    case "star" -> "COPPER_GOLEM_STAR";
                    default -> "COPPER_GOLEM";
                };
                ModelPart root = layerDef(roots, f).bakeRoot();
                new CopperGolemStatueModel(root).setupAnim(Unit.INSTANCE);
                collectExtents(root, ex.points);
            }
            default -> ex.note = "no extents";
        }
        return ex;
    }

    // ------------------------------------------------------- GUI verification
    private static boolean verifyGuiChain(ItemResult item, Variant v, Extents ex, Matrix4f guiMatrix,
                                          GuiTransform gt, StringBuilder outLog) {
        // --- manual: F2 = M_gui * M_json applied to extents
        Matrix4f manual = new Matrix4f(gt.toMatrix()).mul(v.jsonMatrix);
        List<Vector3f> mine = new ArrayList<>();
        for (Vector3f p : ex.points) {
            mine.add(manual.transformPosition(new Vector3f(p)));
        }
        // --- game: ItemStackRenderState.visitExtents (applies itemTransform then localTransform)
        List<Vector3f> game = new ArrayList<>();
        try {
            ItemStackRenderState st = new ItemStackRenderState();
            Field dc = ItemStackRenderState.class.getDeclaredField("displayContext");
            dc.setAccessible(true);
            dc.set(st, ItemDisplayContext.GUI);
            ItemStackRenderState.LayerRenderState layer = st.newLayer();
            ItemTransform tr = new ItemTransform(gt.rotation, gt.translation, gt.scale);
            layer.setItemTransform(tr);
            layer.setLocalTransform(v.jsonMatrix);
            List<Vector3f> pts = ex.points;
            layer.setExtents(() -> pts.stream().map(p -> (Vector3fc) new Vector3f(p)).toArray(Vector3fc[]::new));
            st.visitExtents(pt -> game.add(new Vector3f(pt.x(), pt.y(), pt.z())));
        } catch (Throwable t) {
            outLog.append("visitExtents failed: ").append(t).append('\n');
            return false;
        }
        if (game.size() != mine.size()) {
            outLog.append("size mismatch ").append(game.size()).append(" vs ").append(mine.size()).append('\n');
            return false;
        }
        float maxErr = 0.0F;
        for (int i = 0; i < mine.size(); i++) {
            maxErr = Math.max(maxErr, mine.get(i).distance(game.get(i)));
        }
        outLog.append("extents=").append(mine.size()).append(" maxErr=").append(String.format(Locale.ROOT, "%.9f", maxErr));
        return maxErr < 1e-5F;
    }

    private static JsonObject boundsJson(List<Vector3f> pts, float scale, boolean yDown) {
        JsonObject o = new JsonObject();
        if (pts.isEmpty()) {
            return o;
        }
        float minX = Float.MAX_VALUE, minY = Float.MAX_VALUE, minZ = Float.MAX_VALUE;
        float maxX = -Float.MAX_VALUE, maxY = -Float.MAX_VALUE, maxZ = -Float.MAX_VALUE;
        for (Vector3f p : pts) {
            float x = p.x * scale;
            float y = (yDown ? -p.y : p.y) * scale;
            float z = p.z * scale;
            minX = Math.min(minX, x);
            maxX = Math.max(maxX, x);
            minY = Math.min(minY, y);
            maxY = Math.max(maxY, y);
            minZ = Math.min(minZ, z);
            maxZ = Math.max(maxZ, z);
        }
        o.add("min", vec(minX, minY, minZ));
        o.add("max", vec(maxX, maxY, maxZ));
        return o;
    }

    // ------------------------------------------------------------------ main
    public static void main(String[] args) throws Exception {
        Path jarPath = Path.of(args.length > 0 ? args[0]
                : "D:\\game\\Minecraft\\PCL2\\.minecraft\\versions\\26.3-Fabric 0.20.1\\26.3-Fabric 0.20.1.jar");
        ASSETS = Path.of(args.length > 1 ? args[1] : "D:\\develop\\temp\\creative-specs\\jar");
        Path outJson = Path.of(args.length > 2 ? args[2] : "D:\\develop\\temp\\creative-specs\\special-models.json");
        JAR = new ZipFile(jarPath.toFile());

        Map<ModelLayerLocation, LayerDefinition> roots = LayerDefinitions.createRoots();
        log("layer definitions: " + roots.size());

        // ---------- build type descriptors
        buildTypes(roots);
        JsonObject types = new JsonObject();
        for (TypeSpec spec : TYPES.values()) {
            JsonObject t = new JsonObject();
            t.addProperty("specialId", spec.specialId);
            t.addProperty("renderer", spec.renderer);
            t.addProperty("delegate", spec.delegate);
            t.addProperty("note", spec.note);
            t.addProperty("defaultModel", spec.defaultModel);
            t.add("models", spec.models);
            t.add("extra", spec.extra);
            types.add(spec.name, t);
        }
        addBannerPatterns(types);
        addTexturesToTypes(types);

        // ---------- items
        Path itemsDir = ASSETS.resolve("assets/minecraft/items");
        List<Path> itemFiles = new ArrayList<>();
        if (Files.isDirectory(itemsDir)) {
            try (var s = Files.list(itemsDir)) {
                s.filter(p -> p.toString().endsWith(".json")).sorted().forEach(itemFiles::add);
            }
        }
        JsonObject items = new JsonObject();
        JsonArray itemWarnings = new JsonArray();
        StringBuilder verifyLog = new StringBuilder();
        int specialItemCount = 0;
        JsonArray summaryRows = new JsonArray();

        for (Path p : itemFiles) {
            String id = p.getFileName().toString().replace(".json", "");
            JsonObject root = readJsonFile(p);
            ItemResult item = walkItem(id, root);
            boolean hasSpecial = item.variants.stream().anyMatch(v -> v.leaf.equals("special"));
            boolean has2d = item.variants.stream().anyMatch(v -> v.leaf.equals("model2d"));
            if (!hasSpecial && !has2d) {
                continue;
            }
            if (!hasSpecial) {
                continue; // purely 2D item (e.g. trident gui case) -> not special, note only if it also has special in other contexts
            }
            specialItemCount++;

            // resolve base model properties for each special variant's base
            Set<String> bases = new HashSet<>();
            for (Variant v : item.variants) {
                if (v.leaf.equals("special") && v.base != null) {
                    bases.add(v.base);
                }
            }
            JsonObject baseProps = new JsonObject();
            for (String b : bases) {
                baseProps.add(b, resolveModelProperties(b));
            }
            String baseForGui = item.variants.stream().filter(v -> v.leaf.equals("special")).findFirst().map(v -> v.base).orElse(null);
            JsonObject props = baseForGui == null ? new JsonObject() : resolveModelProperties(baseForGui);
            String guiLight = props.has("guiLight") ? props.get("guiLight").getAsString() : "side";
            GuiTransform gt = parseGuiTransform(props.has("display") ? props.getAsJsonObject("display") : new JsonObject());

            JsonObject io = new JsonObject();
            io.addProperty("id", id);
            io.addProperty("guiLight", guiLight);
            io.addProperty("usesBlockLight", !"front".equals(guiLight));
            io.addProperty("oversizedInGui", item.oversizedInGui);
            io.add("baseGuiTransform", gt.json());
            io.add("baseModels", baseProps);
            JsonArray variantsJson = new JsonArray();
            JsonArray warnings = new JsonArray();
            boolean allVerified = true;
            boolean serializationOk = true;
            JsonObject specialTypeView = new JsonObject();

            // gui matrix P * M_gui (outer pose for gs=1)
            Matrix4f P = new Matrix4f().translation(8.0F, 8.0F, 0.0F).scale(16.0F, -16.0F, 16.0F);
            Matrix4f guiBase = P.mul(gt.toMatrix(), new Matrix4f());

            for (Variant v : item.variants) {
                if (!v.leaf.equals("special")) {
                    continue;
                }
                String typeKey = v.specialType.substring("minecraft:".length());
                specialTypeView.addProperty(v.label, typeKey);
                Extents ex = extentsFor(v.specialType, List.of(v), roots);
                Matrix4f guiMatrix = new Matrix4f(guiBase).mul(v.jsonMatrix);
                boolean ok = verifyGuiChain(item, v, ex, guiMatrix, gt, verifyLog);
                allVerified &= ok;

                // icon space bounds (gs=1, 16px slot, y down)
                List<Vector3f> guiPts = new ArrayList<>();
                for (Vector3f pt : ex.points) {
                    guiPts.add(guiMatrix.transformPosition(new Vector3f(pt)));
                }

                JsonObject vo = new JsonObject();
                vo.addProperty("label", v.label);
                vo.addProperty("specialType", v.specialType);
                vo.add("params", v.params == null ? new JsonObject() : v.params);
                if (v.base != null) {
                    vo.addProperty("base", v.base);
                }
                JsonObject jm = new JsonObject();
                jm.add("raw", v.rawTransformation == null ? com.google.gson.JsonNull.INSTANCE : v.rawTransformation);
                jm.add("matrix", matrix(v.jsonMatrix));
                vo.add("jsonTransform", jm);
                JsonObject gm = new JsonObject();
                JsonArray guiMatrixJson = matrix(guiMatrix);
                Matrix4f roundTrip = fromJson(guiMatrixJson);
                float serializationErr = maxAbsDiff(roundTrip, guiMatrix);
                serializationOk &= serializationErr < 1e-4F;
                gm.add("matrix", guiMatrixJson);
                gm.addProperty("serializationRoundTripError", serializationErr);
                gm.addProperty("space", "model block units -> GUI slot pixels (16x16 at guiScale=1, origin top-left of slot, x right, y down, z + into screen)");
                gm.addProperty("outerPose", "translate(8,8,0)*scale(16,-16,16) for guiScale=1; multiply matrix by guiScale for other scales");
                vo.add("guiMatrix", gm);
                vo.add("iconBoundsPx", boundsJson(guiPts, 1.0F, false));
                vo.add("modelExtentsBlock", boundsJson(ex.points, 1.0F, false));
                vo.addProperty("extentsNote", ex.note);
                vo.addProperty("verifyVisitExtents", ok);
                variantsJson.add(vo);
            }
            io.add("guiVariants", variantsJson);
            // also expose non-gui 2D result if any
            for (Variant v : item.variants) {
                if (v.leaf.equals("model2d")) {
                    io.addProperty("nonSpecialVariant_" + v.label.replace(' ', '_'), v.model2dId);
                }
            }
            io.addProperty("allVariantsVerified", allVerified);
            io.addProperty("matrixSerializationOk", serializationOk);
            item.properties.add("swapAnimationScale", new com.google.gson.JsonPrimitive(item.swapAnimationScale));
            io.add("properties", item.properties);
            io.add("warnings", item.warnings);
            items.add(id, io);

            JsonObject row = new JsonObject();
            row.addProperty("id", id);
            row.addProperty("primaryGuiSpecial", item.variants.stream().filter(v -> v.leaf.equals("special")).findFirst().map(v -> v.specialType).orElse(""));
            row.addProperty("variants", item.variants.size());
            row.addProperty("verified", allVerified);
            summaryRows.add(row);
        }
        log("items with special gui variant: " + specialItemCount);
        int serOk = 0;
        int serBad = 0;
        for (Map.Entry<String, JsonElement> e : items.entrySet()) {
            if (e.getValue().getAsJsonObject().get("matrixSerializationOk").getAsBoolean()) {
                serOk++;
            } else {
                serBad++;
            }
        }
        log("matrix serialization round-trip: ok=" + serOk + " bad=" + serBad);

        // ---------- root JSON
        JsonObject root = new JsonObject();
        String versionJson = readEntry("version.json");
        root.addProperty("schema", 1);
        root.addProperty("name", "Minecraft Java 26.3 special item-model geometry for GUI (display_context=gui)");
        root.addProperty("jar", jarPath.toString());
        if (versionJson != null) {
            JsonObject ver = JsonParser.parseString(versionJson).getAsJsonObject();
            JsonObject v = new JsonObject();
            v.addProperty("id", ver.has("id") ? ver.get("id").getAsString() : "?");
            v.addProperty("name", ver.has("name") ? ver.get("name").getAsString() : "?");
            v.addProperty("world_version", ver.has("world_version") ? ver.get("world_version").getAsInt() : -1);
            v.addProperty("protocol_version", ver.has("protocol_version") ? ver.get("protocol_version").getAsInt() : -1);
            v.addProperty("build_time", ver.has("build_time") ? ver.get("build_time").getAsString() : "?");
            root.add("minecraftVersion", v);
        }
        root.addProperty("generatedBy", "DumpSpecialModels.java (reflection + LayerDefinitions.createRoots + bakeRoot)");
        JsonObject conventions = new JsonObject();
        conventions.addProperty("units", "all positions in px (1 px = 1/16 block) unless field name says Block; part rotations in radians in rotRad; cube UV rects in the model's own texture pixels (textureSize); face uvNormalized in 0..1 of that texture");
        conventions.addProperty("faceOrder", "cube.visibleFaces is in MC polygon build order DOWN,UP,WEST,NORTH,EAST,SOUTH; polygons[] parallels faces{}");
        conventions.addProperty("matrixLayout", "4x4 row-major, column-vector convention: p' = M * p");
        conventions.addProperty("partPoseConvention", "child transform = parent * T(pos/16) * Rz(zRot)*Ry(yRot)*Rx(xRot) using JOML rotationZYX * S(scale)");
        conventions.addProperty("guiIconSpace", "guiMatrix maps model-block coords to GUI slot pixels at guiScale=1; x right, y down, z toward screen(+); slot is 16x16 and clips");
        conventions.addProperty("missingTextureValues", "null when the file was not found in the jar");
        root.add("conventions", conventions);
        root.add("guiPipeline", guiPipelineJson());
        root.add("lighting", lightingJson());
        root.add("types", types);
        root.add("items", items);
        root.add("itemSummary", summaryRows);

        try (Writer w = Files.newBufferedWriter(outJson, StandardCharsets.UTF_8)) {
            GSON.toJson(root, w);
        }
        log("wrote " + outJson);

        // ---------- console summary
        log("---- types ----");
        for (Map.Entry<String, JsonElement> e : types.entrySet()) {
            JsonObject t = e.getValue().getAsJsonObject();
            int models = t.getAsJsonObject("models").size();
            int parts = 0, cubes = 0, quads = 0;
            for (Map.Entry<String, JsonElement> me : t.getAsJsonObject("models").entrySet()) {
                JsonObject rootPart = me.getValue().getAsJsonObject().getAsJsonObject("root");
                parts += countParts(rootPart);
                cubes += countCubes(rootPart);
                quads += countQuads(rootPart);
            }
            log(String.format(Locale.ROOT, "%-22s models=%d parts=%d cubes=%d quads=%d", e.getKey(), models, parts, cubes, quads));
        }
        log("---- item gui matrix samples ----");
        for (String sample : List.of("white_banner", "red_shulker_box", "chest", "ender_chest", "copper_chest",
                "skeleton_skull", "player_head", "conduit", "decorated_pot", "shield", "copper_golem_statue")) {
            if (items.has(sample)) {
                JsonObject it = items.getAsJsonObject(sample);
                JsonArray vs = it.getAsJsonArray("guiVariants");
                if (vs.size() > 0) {
                    log(sample + " -> " + vs.get(0).getAsJsonObject().get("specialType").getAsString()
                            + " verified=" + vs.get(0).getAsJsonObject().get("verifyVisitExtents").getAsBoolean()
                            + " bounds=" + vs.get(0).getAsJsonObject().get("iconBoundsPx"));
                }
            }
        }
        try (Writer w = Files.newBufferedWriter(Path.of(outJson.toString().replace(".json", ".verify.log")), StandardCharsets.UTF_8)) {
            w.write(verifyLog.toString());
        }
        // stdout detailed verification tail
        log("---- verification ----");
        String[] lines = verifyLog.toString().split("\n");
        for (String l : lines) {
            log("  " + l);
        }
        JAR.close();
    }

    private static int countQuads(JsonObject part) {
        int n = 0;
        for (JsonElement c : part.getAsJsonArray("cubes")) {
            n += c.getAsJsonObject().getAsJsonArray("polygons").size();
        }
        for (Map.Entry<String, JsonElement> e : part.getAsJsonObject("children").entrySet()) {
            n += countQuads(e.getValue().getAsJsonObject());
        }
        return n;
    }

    private static JsonObject guiPipelineJson() {
        JsonObject o = new JsonObject();
        o.addProperty("itemAtlasRenderer", "net.minecraft.client.gui.render.GuiItemAtlas");
        o.addProperty("pose", "poseStack.translate(slotLeft + slotSize/2, slotTop + slotSize/2, 0); poseStack.scale(slotSize, -slotSize, slotSize) where slotSize = 16*guiScale");
        o.addProperty("projection", "Projection.setupOrtho(-1000, 1000, textureSize, textureSize, invertY=true) -> orthographic, top-left origin, y down");
        o.addProperty("scissor", "scissor is set to the 16*guiScale slot -> anything outside the slot rectangle is clipped");
        o.addProperty("lighting", "usesBlockLight ? Lighting.Entry.ITEMS_3D : Lighting.Entry.ITEMS_FLAT");
        o.addProperty("oversizedInGui", "Vanilla 26.3 item json files do not set oversized_in_gui (only 7 spear items set swap_animation_scale), "
                + "so every special item icon is rendered through GuiItemAtlas (orthographic, 16x16 slot, clipped). "
                + "OversizedItemRenderer/PIP would apply an extra scale(1,-1,-1) and slot-center correction, but is unused by vanilla data.");
        o.addProperty("sign", "the y=-1 scale of the item atlas plus orthographic invertY yields y down in slot pixel space");
        return o;
    }
}
