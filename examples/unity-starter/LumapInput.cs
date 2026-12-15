using UnityEngine;
#if ENABLE_INPUT_SYSTEM && !ENABLE_LEGACY_INPUT_MANAGER
using UnityEngine.InputSystem;
#endif

namespace Lumap.GameMode
{
    /// <summary>
    /// The few keys and buttons the sample game needs, with whichever input system the project has
    /// switched on (Project Settings, Player, Active Input Handling). New Unity projects have only
    /// the Input System package, where the old Input class throws.
    /// </summary>
    public static class LumapInput
    {
#if ENABLE_INPUT_SYSTEM && !ENABLE_LEGACY_INPUT_MANAGER
        /// <summary>Left and right, -1 to 1: arrows, A and D, or the left stick.</summary>
        public static float Horizontal()
        {
            float x = Gamepad.current != null ? Gamepad.current.leftStick.ReadValue().x : 0f;
            Keyboard k = Keyboard.current;
            if (k != null)
            {
                if (k.leftArrowKey.isPressed || k.aKey.isPressed) x = -1f;
                if (k.rightArrowKey.isPressed || k.dKey.isPressed) x = 1f;
            }
            return Mathf.Clamp(x, -1f, 1f);
        }

        /// <summary>Space, or the lower face button (Cross, A), was pressed this frame.</summary>
        public static bool Launch()
        {
            return (Keyboard.current != null && Keyboard.current.spaceKey.wasPressedThisFrame)
                || (Gamepad.current != null && Gamepad.current.buttonSouth.wasPressedThisFrame);
        }

        /// <summary>R, or Options (Start), was pressed this frame.</summary>
        public static bool Restart()
        {
            return (Keyboard.current != null && Keyboard.current.rKey.wasPressedThisFrame)
                || (Gamepad.current != null && Gamepad.current.startButton.wasPressedThisFrame);
        }
#else
        /// <summary>Left and right, -1 to 1: arrows, A and D, or the left stick.</summary>
        public static float Horizontal()
        {
            return Input.GetAxisRaw("Horizontal");
        }

        /// <summary>Space, or the lower face button (Cross, A), was pressed this frame.</summary>
        public static bool Launch()
        {
            return Input.GetKeyDown(KeyCode.Space) || Input.GetKeyDown(KeyCode.JoystickButton0);
        }

        /// <summary>R, or Options (Start), was pressed this frame.</summary>
        public static bool Restart()
        {
            return Input.GetKeyDown(KeyCode.R) || Input.GetKeyDown(KeyCode.JoystickButton7);
        }
#endif
    }
}
