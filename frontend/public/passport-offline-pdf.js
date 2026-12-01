(() => {
  const input = document.getElementById("offline-pdf");
  const output = document.getElementById("offline-result");
  if (!input || !output) return;
  let job = null;
  input.addEventListener("change", () => {
    job?.terminate();
    output.textContent = "";
    const file = input.files?.[0];
    if (!file) return;
    const current = new Worker("/pdf-hash-worker.js");
    job = current;
    output.textContent = "Файлын SHA-256 тооцож байна…";
    function finish(message) {
      current.terminate();
      if (job !== current) return;
      job = null;
      output.textContent = message;
    }
    current.onmessage = ({ data }) => finish(data.ok
      ? "SHA-256: " + data.hash
      : "PDF файл буруу бүтэцтэй эсвэл хэт том байна.");
    current.onerror = () => finish("Файлын SHA-256 тооцож чадсангүй.");
    current.postMessage(file);
  });
})();
