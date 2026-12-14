let saveHandle;

export function resetSaveFile() {
  saveHandle = undefined;
}

export async function pickSaveFile() {
  if ("showOpenFilePicker" in window && window.top === window) {
    let handle;
    try {
      [handle] = await window.showOpenFilePicker({
        id: "outpost-saves",
        types: [{
          description: "Outpost save files",
          accept: { "application/octet-stream": [".outpost", ".ron"] },
        }],
      });
    } catch (error) {
      if (error.name === "AbortError") return null;
      if (error.name !== "SecurityError") throw error;
    }
    if (handle) {
      const file = await handle.getFile();
      const bytes = await file.arrayBuffer();
      saveHandle = handle;
      return [file.name, bytes];
    }
  }

  return new Promise((resolve, reject) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".outpost,.ron";
    input.hidden = true;
    input.addEventListener("change", async () => {
      input.remove();
      try {
        const file = input.files[0];
        if (file) resetSaveFile();
        resolve(file ? [file.name, await file.arrayBuffer()] : null);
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

async function writeSaveFile(handle, file) {
  const stream = await handle.createWritable();
  try {
    await stream.write(file);
    await stream.close();
  } catch (error) {
    await stream.abort().catch(() => {});
    throw error;
  }
}

export async function saveGameFile(name, bytes, reuse) {
  const file = new Blob([bytes], { type: "application/octet-stream" });
  if (reuse && saveHandle?.name === name) {
    try {
      await writeSaveFile(saveHandle, file);
      return [name, false];
    } catch (error) {
      if (error.name === "AbortError") return null;
      if (!["NotAllowedError", "NotFoundError", "SecurityError"].includes(error.name)) {
        throw error;
      }
    }
  }
  if ("showSaveFilePicker" in window && window.top === window) {
    let handle;
    try {
      handle = await window.showSaveFilePicker({
        id: "outpost-saves",
        suggestedName: name,
        types: [{
          description: "Outpost save files",
          accept: { "application/octet-stream": [".outpost"] },
        }],
      });
    } catch (error) {
      if (error.name === "AbortError") return null;
      if (error.name !== "SecurityError") throw error;
    }
    if (handle) {
      await writeSaveFile(handle, file);
      saveHandle = handle;
      return [handle.name, false];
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
  return [name, true];
}
