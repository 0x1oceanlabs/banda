/** Only mounted after Scan QR code. Leave the camera behind before
 * confirming the invitation, or whenever the app goes into the background. */
import { Camera, CameraView } from "expo-camera"
import { useEffect, useState } from "react"
import { AppState, Text, View } from "react-native"

import { sheet, size, type } from "./look"
import { pairSaid } from "./words"

export function Scanner({ read }: { read: (text: string) => void }) {
  const styles = useStyles()
  const [allowed, setAllowed] = useState<boolean>()
  const [active, setActive] = useState(AppState.currentState === "active")
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    const sub = AppState.addEventListener("change", (state) =>
      setActive(state === "active")
    )
    void Camera.requestCameraPermissionsAsync().then(
      ({ granted }) => setAllowed(granted),
      () => setFailed(true)
    )
    return () => sub.remove()
  }, [])

  // Returning from Settings can grant access. Check without asking twice.
  useEffect(() => {
    if (!active || allowed !== false) return
    void Camera.getCameraPermissionsAsync().then(
      ({ granted }) => setAllowed(granted),
      () => setFailed(true)
    )
  }, [active, allowed])

  if (failed || allowed === false)
    return (
      <Text style={styles.notice}>
        {failed ? pairSaid.unavailable : pairSaid.denied}
      </Text>
    )
  return (
    <View style={styles.finder}>
      {allowed && active ? (
        <CameraView
          style={styles.preview}
          facing="back"
          barcodeScannerSettings={{ barcodeTypes: ["qr"] }}
          onMountError={() => setFailed(true)}
          onBarcodeScanned={({ type, raw, data }) => {
            // Android can format a QR for display. Check what it actually read.
            if (type === "qr" && AppState.currentState === "active")
              read(raw ?? data ?? "")
          }}
        />
      ) : null}
    </View>
  )
}

const useStyles = sheet((look) => ({
  notice: { ...type.ui, color: look.muted, textAlign: "center" },
  finder: {
    width: "100%",
    maxWidth: size.finder,
    aspectRatio: 1,
    overflow: "hidden",
    borderRadius: size.box,
    backgroundColor: look.block,
  },
  preview: { flex: 1 },
}))
