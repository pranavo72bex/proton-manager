import React from 'react';
import { EventsEmit } from '../../wailsjs/runtime/runtime';

function DownloadProgress({ progress, onCancel }) {
    const handleCancel = () => {
        if (onCancel) onCancel();
        EventsEmit("cancelDownload");
    };

    return (
        <div
            style={{
                position: "absolute",
                left: 0,
                right: 0,
                bottom: 0,
                background: "#222b3a",
                padding: 16,
                display: "flex",
                justifyContent: "center",
                alignItems: "center",
                zIndex: 10
            }}
        >
            <progress value={progress} max="100" style={{ width: 300 }} />
            <span style={{ marginLeft: 8, color: "#fff" }}>{progress.toFixed(1)}%</span>
            <button
                onClick={handleCancel}
                style={{
                    marginLeft: 16,
                    background: "none",
                    border: "none",
                    color: "#fff",
                    fontSize: 22,
                    cursor: "pointer"
                }}
                title="Cancel download"
            >
                &#10005;
            </button>
        </div>
    );
}

export default DownloadProgress;