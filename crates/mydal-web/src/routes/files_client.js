(() => {
    const formatBytes = (bytes) => {
        const units = ["B", "KiB", "MiB", "GiB", "TiB"];
        let value = bytes;
        let idx = 0;
        while (value >= 1024 && idx < units.length - 1) {
            value /= 1024;
            idx += 1;
        }
        if (idx === 0) {
            return `${value} B`;
        }
        const digits = idx >= 3 ? 2 : 1;
        return `${value.toFixed(digits)} ${units[idx]}`;
    };

    // Upload files button -> native file picker -> confirmation card
    const uploadTrigger = document.getElementById("upload-trigger-btn");
    const uploadInput = document.getElementById("upload-files-input");
    const previewCard = document.getElementById("upload-preview-card");
    const previewList = document.getElementById("upload-preview-list");
    const previewSummary = document.getElementById("upload-preview-summary");
    const cancelUploadBtn = document.getElementById("upload-cancel-btn");

    const resetUploadPreview = () => {
        if (uploadInput) {
            uploadInput.value = "";
        }
        if (previewList) {
            previewList.replaceChildren();
        }
        if (previewCard) {
            previewCard.classList.add("hidden");
        }
    };

    if (uploadTrigger && uploadInput) {
        uploadTrigger.addEventListener("click", () => {
            uploadInput.click();
        });

        uploadInput.addEventListener("change", () => {
            const files = Array.from(uploadInput.files || []);
            if (files.length === 0) {
                resetUploadPreview();
                return;
            }

            previewList.replaceChildren();
            let totalBytes = 0;
            for (const file of files) {
                totalBytes += file.size;
                const li = document.createElement("li");
                li.className = "flex items-center justify-between gap-4 py-1.5 text-xs font-mono";

                const nameSpan = document.createElement("span");
                nameSpan.className = "truncate text-slate-200";
                nameSpan.textContent = file.name;

                const sizeSpan = document.createElement("span");
                sizeSpan.className = "shrink-0 text-slate-400";
                sizeSpan.textContent = formatBytes(file.size);

                li.appendChild(nameSpan);
                li.appendChild(sizeSpan);
                previewList.appendChild(li);
            }

            if (previewSummary) {
                previewSummary.textContent =
                    `${files.length} file(s) selected (${formatBytes(totalBytes)} total)`;
            }
            previewCard.classList.remove("hidden");
        });
    }

    if (cancelUploadBtn) {
        cancelUploadBtn.addEventListener("click", resetUploadPreview);
    }

    // New directory button -> browser prompt -> hidden mkdir form submit
    const mkdirTrigger = document.getElementById("mkdir-trigger-btn");
    const mkdirForm = document.getElementById("mkdir-form");
    const mkdirInput = document.getElementById("mkdir-directory-name");

    if (mkdirTrigger && mkdirForm && mkdirInput) {
        mkdirTrigger.addEventListener("click", () => {
            const raw = window.prompt("Enter new directory name:");
            if (raw === null) {
                return;
            }
            const trimmed = raw.trim();
            if (trimmed.length === 0) {
                return;
            }
            mkdirInput.value = trimmed;
            mkdirForm.submit();
        });
    }

    // Bulk download checkbox selection state
    const selectAll = document.getElementById("select-all-entries");
    const downloadSelectedBtn = document.getElementById("download-selected-btn");
    const itemCheckboxes = () => Array.from(document.querySelectorAll(".entry-select-checkbox"));

    const syncSelectionState = () => {
        const boxes = itemCheckboxes();
        const checkedCount = boxes.filter((box) => box.checked).length;

        if (selectAll) {
            selectAll.checked = boxes.length > 0 && checkedCount === boxes.length;
            selectAll.indeterminate = checkedCount > 0 && checkedCount < boxes.length;
        }
        if (downloadSelectedBtn) {
            downloadSelectedBtn.disabled = checkedCount === 0;
            downloadSelectedBtn.textContent =
                checkedCount > 0 ? `Download selected (${checkedCount})` : "Download selected";
        }
    };

    if (selectAll) {
        selectAll.addEventListener("change", () => {
            for (const box of itemCheckboxes()) {
                box.checked = selectAll.checked;
            }
            syncSelectionState();
        });
    }

    for (const box of itemCheckboxes()) {
        box.addEventListener("change", syncSelectionState);
    }

    syncSelectionState();
})();
