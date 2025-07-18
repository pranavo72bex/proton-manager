import React from 'react';
function DropDown({ options, selected, onChange }) {
    return (
        <select
            className="
                bg-[#111922]
                text-[#c7d5e0]
                border border-[#23262e]
                rounded-[6px]
                px-[14px] pr-[36px] py-[10px]
                text-[1.08rem]
                outline-none
                appearance-none
                transition-colors transition-shadow duration-200
                shadow-[0_2px_8px_#00000022,inset_0_1px_3px_#23262e]
                cursor-pointer
                min-w-[200px]
                font-sans font-medium
                focus:border-[#66c0f4]
                focus:bg-[#151f2a]
                focus:shadow-[0_0_0_2px_#66c0f455,0_2px_8px_#00000022]
                hover:border-[#3a9ff3]
                hover:bg-[#151f2a]
            "
            value={selected}
            onChange={(e) => onChange(e.target.value)}
            style={{
                backgroundImage:
                    "url(\"data:image/svg+xml;utf8,<svg fill='lightgray' height='16' viewBox='0 0 24 24' width='16' xmlns='http://www.w3.org/2000/svg'><path d='M7 10l5 5 5-5z'/></svg>\")",
                backgroundRepeat: "no-repeat",
                backgroundPosition: "right 12px center",
                backgroundSize: "18px 18px",
            }}
        >
            {options.map((option, index) => (
                <option
                    key={index}
                    value={option.value}
                    className="bg-[#111922] text-[#c7d5e0] text-base"
                >
                    {option.label}
                </option>
            ))}
        </select>
    );
}

export default DropDown;