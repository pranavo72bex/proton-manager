import React from 'react';
import { EventsEmit } from '../../wailsjs/runtime/runtime';

function DownloadProgress({ progress, onCancel }) {
    const handleCancel = () => {
        if (onCancel) onCancel();
        EventsEmit("cancelDownload");
    };

    return (
        <div className="absolute left-0 right-0 bottom-0 z-10 bg-[#222b3a] flex justify-center items-center p-4">
            <progress value={progress} max="100" className="w-[300px] h-3 rounded bg-[#151f2a] accent-[#66c0f4]" />
            <span className="ml-8 text-[#fff] font-medium">{progress.toFixed(1)}%</span>
            <button
                className="
                    ml-4
                    rounded-full
                    w-10 h-10
                    flex items-center justify-center
                    text-[#000] font-bold
                    text-2xl
                    cursor-pointer
                    border-none
                    transition-all
                    duration-150
                "
                onClick={handleCancel}
                title="Cancel download"
            >
                &#10005;
            </button>
        </div>
    );
}

export default DownloadProgress;