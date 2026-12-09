// Pixel Forge importer for Unity, version 1.
//
// Pixel Forge's "Unity" sync target writes a sprite sheet (name.png), its
// data (name.json, in Aseprite's format) and, when the art has normal
// maps, name_n.png. Pixel Forge copies this file into
// Assets/Editor/PixelForge/ beside them. When the sheet is imported it:
//
//   - sets the texture up for pixel art (Sprite, Multiple, Point filter,
//     no compression, no mipmaps) and slices it into one sprite per frame,
//   - gives the sprites the normal map as their _NormalMap secondary
//     texture, for the 2D lights of the Universal Render Pipeline,
//   - makes an animation clip per tag (name_tag.anim), with each frame's
//     own duration, for a SpriteRenderer, and an animator controller
//     (name.controller) with a state per clip, if there isn't one yet.
//
// Clips are updated in place on each sync, so references to them keep
// working. Pixels per unit is set only on the first import: change it in
// the Inspector and it stays. Works in Unity 2021.3 and later.

#if UNITY_EDITOR
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.Animations;
using UnityEngine;

namespace PixelForge
{
    public class PixelForgeImporter : AssetPostprocessor
    {
        const string App = "pixel-forge";
        const string NormalSuffix = "_n";

        [Serializable] class Rect { public int x, y, w, h; }
        [Serializable] class Size { public int w, h; }
        [Serializable] class Frame { public Rect frame; public int duration; }
        [Serializable] class Tag { public string name; public int from, to; public string direction; }
        [Serializable] class Meta { public string app; public Size size; public string scale; public Tag[] frameTags; }
        [Serializable] class Sheet { public Frame[] frames; public Meta meta; }

        /// The sheet data beside a sheet, if Pixel Forge wrote it.
        static Sheet Load(string pngPath)
        {
            var json = Path.ChangeExtension(pngPath, ".json");
            if (!File.Exists(json)) return null;
            try
            {
                var sheet = JsonUtility.FromJson<Sheet>(File.ReadAllText(json));
                if (sheet == null || sheet.meta == null || sheet.frames == null) return null;
                if (sheet.meta.app == null || !sheet.meta.app.Contains(App)) return null;
                return sheet;
            }
            catch (Exception)
            {
                return null;
            }
        }

        static bool IsNormalMap(string path, out string sheetPath)
        {
            sheetPath = null;
            var stem = Path.GetFileNameWithoutExtension(path);
            if (!stem.EndsWith(NormalSuffix)) return false;
            var dir = Path.GetDirectoryName(path);
            sheetPath = Path.Combine(dir ?? "", stem.Substring(0, stem.Length - NormalSuffix.Length) + ".png")
                .Replace('\\', '/');
            return Load(sheetPath) != null;
        }

        void OnPreprocessTexture()
        {
            var importer = (TextureImporter)assetImporter;
            if (IsNormalMap(assetPath, out _))
            {
                // normals are data, not colours
                importer.textureType = TextureImporterType.Default;
                importer.sRGBTexture = false;
                importer.filterMode = FilterMode.Point;
                importer.textureCompression = TextureImporterCompression.Uncompressed;
                importer.mipmapEnabled = false;
                return;
            }
            var sheet = Load(assetPath);
            if (sheet == null) return;
            int scale = 1;
            int.TryParse(sheet.meta.scale, out scale);
            if (importer.importSettingsMissing)
                importer.spritePixelsPerUnit = 16 * Math.Max(1, scale);
            importer.textureType = TextureImporterType.Sprite;
            importer.spriteImportMode = SpriteImportMode.Multiple;
            importer.filterMode = FilterMode.Point;
            importer.textureCompression = TextureImporterCompression.Uncompressed;
            importer.mipmapEnabled = false;
            importer.alphaIsTransparency = true;

            var stem = Path.GetFileNameWithoutExtension(assetPath);
            var sprites = new List<SpriteMetaData>();
            for (int i = 0; i < sheet.frames.Length; i++)
            {
                var r = sheet.frames[i].frame;
                sprites.Add(new SpriteMetaData
                {
                    name = stem + "_" + i,
                    // Unity counts up from the bottom of the texture
                    rect = new UnityEngine.Rect(r.x, sheet.meta.size.h - r.y - r.h, r.w, r.h),
                    alignment = (int)SpriteAlignment.Center,
                    pivot = new Vector2(0.5f, 0.5f),
                });
            }
#pragma warning disable 0618 // simpler than the 2D Sprite package's API, and still works
            importer.spritesheet = sprites.ToArray();
#pragma warning restore 0618

            var normalPath = Path.Combine(Path.GetDirectoryName(assetPath) ?? "", stem + NormalSuffix + ".png")
                .Replace('\\', '/');
            var normal = AssetDatabase.LoadAssetAtPath<Texture2D>(normalPath);
            importer.secondarySpriteTextures = normal == null
                ? new SecondarySpriteTexture[0]
                : new[] { new SecondarySpriteTexture { name = "_NormalMap", texture = normal } };
        }

        static void OnPostprocessAllAssets(string[] imported, string[] deleted, string[] moved, string[] movedFrom)
        {
            var reimport = new HashSet<string>();
            foreach (var path in imported)
            {
                var ext = Path.GetExtension(path).ToLowerInvariant();
                if (ext == ".json")
                {
                    // the data changed: slice the sheet again
                    var png = Path.ChangeExtension(path, ".png");
                    if (Load(png) != null && File.Exists(png)) reimport.Add(png);
                }
                else if (ext == ".png")
                {
                    if (IsNormalMap(path, out var sheetPath))
                    {
                        // the sheet's sprites need to know about it
                        if (File.Exists(sheetPath)) reimport.Add(sheetPath);
                    }
                    else if (Load(path) != null)
                    {
                        MakeClips(path, Load(path));
                    }
                }
            }
            foreach (var png in reimport.Where(p => !imported.Contains(p)))
                AssetDatabase.ImportAsset(png, ImportAssetOptions.ForceUpdate);
        }

        /// The frames a tag plays, in its direction.
        static List<int> Sequence(Tag t)
        {
            var frames = Enumerable.Range(t.from, t.to - t.from + 1).ToList();
            switch (t.direction)
            {
                case "reverse":
                    frames.Reverse();
                    return frames;
                case "pingpong":
                case "pingpong_reverse":
                    var back = Enumerable.Range(t.from + 1, Math.Max(0, t.to - t.from - 1)).Reverse();
                    frames.AddRange(back);
                    return frames;
                default:
                    return frames;
            }
        }

        static void MakeClips(string pngPath, Sheet sheet)
        {
            var stem = Path.GetFileNameWithoutExtension(pngPath);
            var dir = Path.GetDirectoryName(pngPath)?.Replace('\\', '/') ?? "Assets";
            var sprites = AssetDatabase.LoadAllAssetsAtPath(pngPath).OfType<Sprite>()
                .ToDictionary(s => s.name);
            if (sprites.Count == 0) return;

            var tags = sheet.meta.frameTags != null && sheet.meta.frameTags.Length > 0
                ? sheet.meta.frameTags
                : new[] { new Tag { name = "default", from = 0, to = sheet.frames.Length - 1, direction = "forward" } };
            var binding = EditorCurveBinding.PPtrCurve("", typeof(SpriteRenderer), "m_Sprite");
            var clips = new List<AnimationClip>();
            foreach (var tag in tags)
            {
                var keys = new List<ObjectReferenceKeyframe>();
                float time = 0;
                Sprite last = null;
                foreach (var f in Sequence(tag))
                {
                    if (f < 0 || f >= sheet.frames.Length) continue;
                    if (!sprites.TryGetValue(stem + "_" + f, out last)) continue;
                    keys.Add(new ObjectReferenceKeyframe { time = time, value = last });
                    time += Math.Max(10, sheet.frames[f].duration) / 1000f;
                }
                if (last == null) continue;
                // hold the last frame for its own duration
                keys.Add(new ObjectReferenceKeyframe { time = time, value = last });

                var safe = string.Concat(tag.name.Split(Path.GetInvalidFileNameChars()));
                var clipPath = dir + "/" + stem + "_" + safe + ".anim";
                var clip = AssetDatabase.LoadAssetAtPath<AnimationClip>(clipPath);
                var created = clip == null;
                if (created) clip = new AnimationClip { name = stem + "_" + safe };
                clip.frameRate = 1000; // keys land on each frame's own millisecond
                AnimationUtility.SetObjectReferenceCurve(clip, binding, keys.ToArray());
                var settings = AnimationUtility.GetAnimationClipSettings(clip);
                settings.loopTime = true;
                AnimationUtility.SetAnimationClipSettings(clip, settings);
                if (created) AssetDatabase.CreateAsset(clip, clipPath);
                else EditorUtility.SetDirty(clip);
                clips.Add(clip);
            }

            var controllerPath = dir + "/" + stem + ".controller";
            if (clips.Count > 0 && AssetDatabase.LoadAssetAtPath<AnimatorController>(controllerPath) == null)
            {
                var controller = AnimatorController.CreateAnimatorControllerAtPathWithClip(controllerPath, clips[0]);
                var machine = controller.layers[0].stateMachine;
                foreach (var clip in clips.Skip(1))
                    machine.AddState(clip.name).motion = clip;
            }
            AssetDatabase.SaveAssets();
        }
    }
}
#endif
