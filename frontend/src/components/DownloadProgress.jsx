import React from 'react';

function DownloadProgress({ progress }) {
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
        </div>
    );
}

export default DownloadProgress;