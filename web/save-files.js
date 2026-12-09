export function pickSaveFile() {
  return new Promise((resolve, reject) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".outpost,.ron";
    input.hidden = true;
    input.addEventListener("change", async () => {
      input.remove();
      try {
        resolve(input.files[0] ? await input.files[0].arrayBuffer() : null);
      } catch (error) {
        reject(error);
      }
    }, { once: true });
    input.addEventListener("cancel", () => {
      input.remove();
      resolve(null);
    }, { once: true });
    document.body.append(input);
    try {
      if (input.showPicker) input.showPicker();
      else input.click();
    } catch (error) {
      input.remove();
      reject(error);
    }
  });
}

export async function saveGameFile(name, bytes) {
  const file = new Blob([bytes], { type: "application/octet-stream" });
  if ("showSaveFilePicker" in window && window.top === window) {
    let handle;
    try {
      handle = await window.showSaveFilePicker({
        suggestedName: name,
        types: [{
          description: "Outpost save files",
          accept: { "application/octet-stream": [".outpost"] },
        }],
      });
    } catch (error) {
      if (error.name === "AbortError") return;
      if (error.name !== "SecurityError") throw error;
    }
    if (handle) {
      const stream = await handle.createWritable();
      try {
        await stream.write(file);
        await stream.close();
      } catch (error) {
        await stream.abort().catch(() => {});
        throw error;
      }
      return;
    }
  }

  const url = URL.createObjectURL(file);
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
