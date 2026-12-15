using System;
using System.Reflection;
using UnityEngine;

namespace Lumap.GameMode
{
    /// <summary>
    /// Hands <see cref="LumapStage"/>'s picture to KlakSpout's SpoutSender, with the name lumap
    /// looks for, when the game starts and whenever stage.json is read again. There is nothing to
    /// choose in the Inspector: add a Spout Sender component anywhere in the scene.
    ///
    /// The sender is found by its type's name, so the project also compiles before KlakSpout is
    /// installed.
    /// </summary>
    [RequireComponent(typeof(LumapStage))]
    public class LumapSpout : MonoBehaviour
    {
        const string SenderType = "Klak.Spout.SpoutSender";

        LumapStage _stage;

        void Start()
        {
            _stage = GetComponent<LumapStage>();
            _stage.KitLoaded += Connect;
            Connect(_stage.Kit);
        }

        void OnDestroy()
        {
            if (_stage != null)
            {
                _stage.KitLoaded -= Connect;
            }
        }

        void Connect(StageKitData kit)
        {
            Component sender = FindSender();
            if (sender == null)
            {
                Debug.LogWarning("[LumapSpout] No Spout Sender in the scene. Install KlakSpout and add a Spout Sender component to the camera.");
                return;
            }
            string name = kit == null || string.IsNullOrEmpty(kit.spout_sender) ? "lumap-game" : kit.spout_sender;
            Type type = sender.GetType();
            PropertyInfo method = type.GetProperty("captureMethod");
            if (method != null && method.PropertyType.IsEnum)
            {
                method.SetValue(sender, Enum.Parse(method.PropertyType, "Texture"));
            }
            type.GetProperty("sourceTexture")?.SetValue(sender, _stage.stageTexture);
            type.GetProperty("spoutName")?.SetValue(sender, name);
            Debug.Log($"[LumapSpout] Sending {_stage.stageTexture.width}x{_stage.stageTexture.height} as '{name}'.");
        }

        Component FindSender()
        {
            foreach (MonoBehaviour b in Resources.FindObjectsOfTypeAll<MonoBehaviour>())
            {
                // A prefab in the project is found too; only one in the scene sends.
                if (b.gameObject.scene.IsValid() && b.GetType().FullName == SenderType)
                {
                    return b;
                }
            }
            return null;
        }
    }
}
